// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Dependency Tracking for AXIOM
//
// This module builds and maintains the dependency graph between
// cached computation results. When a source value changes, we
// can precisely determine which cached results need invalidation.

use dashmap::DashMap;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use crate::expr::Expr;
use crate::hash::{hash_expr, ContentHash};

/// A node in the dependency graph
#[derive(Debug, Clone)]
pub struct DependencyNode {
    /// The hash of this expression
    pub hash: ContentHash,
    /// Direct dependencies (expressions this depends on)
    pub depends_on: HashSet<ContentHash>,
    /// Dependents (expressions that depend on this)
    pub depended_by: HashSet<ContentHash>,
}

impl DependencyNode {
    pub fn new(hash: ContentHash) -> Self {
        DependencyNode {
            hash,
            depends_on: HashSet::new(),
            depended_by: HashSet::new(),
        }
    }
}

/// Dependency graph for tracking expression relationships
///
/// The graph tracks:
/// - Which expressions depend on which other expressions
/// - Reverse dependencies for efficient invalidation
///
/// This enables precise cache invalidation: when a source changes,
/// we invalidate only the expressions that transitively depend on it.
pub struct DependencyGraph {
    /// Map from hash to node
    nodes: DashMap<ContentHash, DependencyNode>,
}

impl DependencyGraph {
    /// Create a new empty dependency graph
    pub fn new() -> Self {
        DependencyGraph {
            nodes: DashMap::new(),
        }
    }

    /// Register an expression and its dependencies
    pub fn register(&self, expr: &Expr) -> ContentHash {
        let hash = hash_expr(expr);
        
        // Get or create node
        if !self.nodes.contains_key(&hash) {
            self.nodes.insert(hash.clone(), DependencyNode::new(hash.clone()));
        }

        // Extract dependencies from expression
        let deps = self.extract_dependencies(expr);
        
        // Update dependency relationships
        for dep_hash in &deps {
            // Ensure dependency node exists
            if !self.nodes.contains_key(dep_hash) {
                self.nodes.insert(dep_hash.clone(), DependencyNode::new(dep_hash.clone()));
            }

            // Add edge: hash depends on dep_hash
            if let Some(mut node) = self.nodes.get_mut(&hash) {
                node.depends_on.insert(dep_hash.clone());
            }

            // Add reverse edge: dep_hash is depended on by hash
            if let Some(mut dep_node) = self.nodes.get_mut(dep_hash) {
                dep_node.depended_by.insert(hash.clone());
            }
        }

        hash
    }

    /// Extract direct dependencies from an expression
    fn extract_dependencies(&self, expr: &Expr) -> HashSet<ContentHash> {
        let mut deps = HashSet::new();
        self.collect_dependencies(expr, &mut deps);
        deps
    }

    fn collect_dependencies(&self, expr: &Expr, deps: &mut HashSet<ContentHash>) {
        match expr {
            Expr::Const(_) | Expr::Var(_) | Expr::Identity => {}
            
            Expr::Ref(hash) => {
                deps.insert(hash.clone());
            }
            
            Expr::Apply { function, args } => {
                // Function itself is a dependency
                deps.insert(function.clone());
                
                // Arguments are dependencies
                for arg in args {
                    let arg_hash = hash_expr(arg);
                    deps.insert(arg_hash);
                    self.collect_dependencies(arg, deps);
                }
            }
            
            Expr::Compose { outer, inner } => {
                let outer_hash = hash_expr(outer);
                let inner_hash = hash_expr(inner);
                deps.insert(outer_hash);
                deps.insert(inner_hash);
                self.collect_dependencies(outer, deps);
                self.collect_dependencies(inner, deps);
            }
            
            Expr::Par(exprs) => {
                for e in exprs {
                    let e_hash = hash_expr(e);
                    deps.insert(e_hash);
                    self.collect_dependencies(e, deps);
                }
            }
            
            Expr::Cond { condition, consequent, alternative } => {
                for e in [condition.as_ref(), consequent.as_ref(), alternative.as_ref()] {
                    let e_hash = hash_expr(e);
                    deps.insert(e_hash);
                    self.collect_dependencies(e, deps);
                }
            }
            
            Expr::Fold { function, init, collection } => {
                deps.insert(function.clone());
                for e in [init.as_ref(), collection.as_ref()] {
                    let e_hash = hash_expr(e);
                    deps.insert(e_hash);
                    self.collect_dependencies(e, deps);
                }
            }
            
            Expr::Let { value, body, .. } => {
                for e in [value.as_ref(), body.as_ref()] {
                    let e_hash = hash_expr(e);
                    deps.insert(e_hash);
                    self.collect_dependencies(e, deps);
                }
            }
        }
    }

    /// Get all expressions that transitively depend on the given hash
    ///
    /// This is used for precise cache invalidation: when `hash` changes,
    /// all returned hashes need to be invalidated.
    pub fn get_transitive_dependents(&self, hash: &ContentHash) -> HashSet<ContentHash> {
        let mut dependents = HashSet::new();
        let mut queue = VecDeque::new();
        
        queue.push_back(hash.clone());
        
        while let Some(current) = queue.pop_front() {
            if let Some(node) = self.nodes.get(&current) {
                for dependent in &node.depended_by {
                    if !dependents.contains(dependent) {
                        dependents.insert(dependent.clone());
                        queue.push_back(dependent.clone());
                    }
                }
            }
        }
        
        dependents
    }

    /// Get direct dependencies of an expression
    pub fn get_dependencies(&self, hash: &ContentHash) -> Option<HashSet<ContentHash>> {
        self.nodes.get(hash).map(|n| n.depends_on.clone())
    }

    /// Get direct dependents of an expression
    pub fn get_dependents(&self, hash: &ContentHash) -> Option<HashSet<ContentHash>> {
        self.nodes.get(hash).map(|n| n.depended_by.clone())
    }

    /// Check if a dependency relationship exists
    pub fn has_dependency(&self, from: &ContentHash, to: &ContentHash) -> bool {
        self.nodes.get(from).map_or(false, |n| n.depends_on.contains(to))
    }

    /// Remove a node and all its edges
    pub fn remove(&self, hash: &ContentHash) {
        if let Some((_, node)) = self.nodes.remove(hash) {
            // Remove from dependents' depends_on
            for dependent in &node.depended_by {
                if let Some(mut dep_node) = self.nodes.get_mut(dependent) {
                    dep_node.depends_on.remove(hash);
                }
            }
            
            // Remove from dependencies' depended_by
            for dep in &node.depends_on {
                if let Some(mut dep_node) = self.nodes.get_mut(dep) {
                    dep_node.depended_by.remove(hash);
                }
            }
        }
    }

    /// Get the number of nodes in the graph
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Check if the graph is empty
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Clear the entire graph
    pub fn clear(&self) {
        self.nodes.clear();
    }

    /// Check for cycles starting from a given hash
    ///
    /// Returns true if a cycle is detected
    pub fn has_cycle_from(&self, start: &ContentHash) -> bool {
        let mut visited = HashSet::new();
        let mut stack = HashSet::new();
        
        self.dfs_cycle_detect(start, &mut visited, &mut stack)
    }

    fn dfs_cycle_detect(
        &self,
        current: &ContentHash,
        visited: &mut HashSet<ContentHash>,
        stack: &mut HashSet<ContentHash>,
    ) -> bool {
        if stack.contains(current) {
            return true; // Cycle detected
        }
        
        if visited.contains(current) {
            return false; // Already fully explored
        }
        
        visited.insert(current.clone());
        stack.insert(current.clone());
        
        if let Some(node) = self.nodes.get(current) {
            for dep in &node.depends_on {
                if self.dfs_cycle_detect(dep, visited, stack) {
                    return true;
                }
            }
        }
        
        stack.remove(current);
        false
    }

    /// Get all root nodes (nodes with no dependencies)
    pub fn get_roots(&self) -> Vec<ContentHash> {
        self.nodes
            .iter()
            .filter(|n| n.depends_on.is_empty())
            .map(|n| n.hash.clone())
            .collect()
    }

    /// Get all leaf nodes (nodes with no dependents)
    pub fn get_leaves(&self) -> Vec<ContentHash> {
        self.nodes
            .iter()
            .filter(|n| n.depended_by.is_empty())
            .map(|n| n.hash.clone())
            .collect()
    }

    /// Topological sort of the graph
    ///
    /// Returns nodes in an order where dependencies come before dependents.
    /// Returns None if the graph has cycles.
    pub fn topological_sort(&self) -> Option<Vec<ContentHash>> {
        let mut in_degree: HashMap<ContentHash, usize> = HashMap::new();
        let mut result = Vec::new();
        let mut queue = VecDeque::new();
        
        // Calculate in-degrees
        for node in self.nodes.iter() {
            in_degree.entry(node.hash.clone()).or_insert(0);
            for dep in &node.depends_on {
                *in_degree.entry(dep.clone()).or_insert(0) += 0;
            }
        }
        
        for node in self.nodes.iter() {
            *in_degree.entry(node.hash.clone()).or_insert(0) += node.depends_on.len();
        }
        
        // Find nodes with in-degree 0
        for (hash, degree) in &in_degree {
            if *degree == 0 {
                queue.push_back(hash.clone());
            }
        }
        
        while let Some(current) = queue.pop_front() {
            result.push(current.clone());
            
            if let Some(node) = self.nodes.get(&current) {
                for dependent in &node.depended_by {
                    if let Some(degree) = in_degree.get_mut(dependent) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push_back(dependent.clone());
                        }
                    }
                }
            }
        }
        
        if result.len() == self.nodes.len() {
            Some(result)
        } else {
            None // Cycle detected
        }
    }
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for DependencyGraph {
    fn clone(&self) -> Self {
        let new_graph = DependencyGraph::new();
        for entry in self.nodes.iter() {
            new_graph.nodes.insert(entry.key().clone(), entry.value().clone());
        }
        new_graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;

    #[test]
    fn test_register_simple() {
        let graph = DependencyGraph::new();
        let expr = Expr::constant(Value::int(42));
        
        let hash = graph.register(&expr);
        assert!(graph.nodes.contains_key(&hash));
    }

    #[test]
    fn test_dependency_tracking() {
        let graph = DependencyGraph::new();
        
        // Create expressions with dependencies
        let const1 = Expr::constant(Value::int(1));
        let const2 = Expr::constant(Value::int(2));
        let add = Expr::apply_named("add", vec![const1.clone(), const2.clone()]);
        
        graph.register(&const1);
        graph.register(&const2);
        let add_hash = graph.register(&add);
        
        // add should depend on const1 and const2
        let deps = graph.get_dependencies(&add_hash).unwrap();
        assert!(deps.len() >= 2);
    }

    #[test]
    fn test_transitive_dependents() {
        let graph = DependencyGraph::new();
        
        // A -> B -> C
        let a = Expr::constant(Value::int(1));
        let a_hash = graph.register(&a);
        
        let b = Expr::apply_named("f", vec![Expr::reference(a_hash.clone())]);
        let b_hash = graph.register(&b);
        
        let c = Expr::apply_named("g", vec![Expr::reference(b_hash.clone())]);
        let c_hash = graph.register(&c);
        
        // Changing A should invalidate B and C
        let dependents = graph.get_transitive_dependents(&a_hash);
        assert!(dependents.contains(&b_hash));
        assert!(dependents.contains(&c_hash));
    }

    #[test]
    fn test_remove_node() {
        let graph = DependencyGraph::new();
        
        let expr = Expr::constant(Value::int(42));
        let hash = graph.register(&expr);
        
        assert!(graph.nodes.contains_key(&hash));
        graph.remove(&hash);
        assert!(!graph.nodes.contains_key(&hash));
    }

    #[test]
    fn test_cycle_detection() {
        let graph = DependencyGraph::new();
        
        // Create a simple non-cyclic graph
        let a = Expr::constant(Value::int(1));
        let a_hash = graph.register(&a);
        
        assert!(!graph.has_cycle_from(&a_hash));
    }

    #[test]
    fn test_roots_and_leaves() {
        let graph = DependencyGraph::new();
        
        let a = Expr::constant(Value::int(1));
        let _a_hash = graph.register(&a);
        
        // Constants are both roots and leaves
        assert!(!graph.get_roots().is_empty());
        assert!(!graph.get_leaves().is_empty());
    }

    #[test]
    fn test_topological_sort() {
        let graph = DependencyGraph::new();
        
        // Simple DAG
        let a = Expr::constant(Value::int(1));
        let b = Expr::constant(Value::int(2));
        
        graph.register(&a);
        graph.register(&b);
        
        let sorted = graph.topological_sort();
        assert!(sorted.is_some());
        assert_eq!(sorted.unwrap().len(), 2);
    }
}
