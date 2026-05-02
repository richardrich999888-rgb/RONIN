// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Precise Cache Invalidation for AXIOM
//
// This module provides the invalidation algorithm that ensures
// cache consistency when source data changes. It uses the dependency
// graph to invalidate only the affected expressions.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::cache::Cache;
use crate::depend::DependencyGraph;
use crate::hash::ContentHash;

/// Statistics for invalidation operations
#[derive(Debug, Default)]
pub struct InvalidationStats {
    /// Total invalidations performed
    pub total: AtomicU64,
    /// Precise invalidations (using dependency graph)
    pub precise: AtomicU64,
    /// Cascaded invalidations (transitive dependents)
    pub cascaded: AtomicU64,
}

impl InvalidationStats {
    /// Calculate precision ratio
    pub fn precision_ratio(&self) -> f64 {
        let total = self.total.load(Ordering::Relaxed) as f64;
        let cascaded = self.cascaded.load(Ordering::Relaxed) as f64;
        if total == 0.0 {
            1.0
        } else {
            1.0 - (cascaded / total)
        }
    }
}

/// Configuration for the invalidator
#[derive(Debug, Clone)]
pub struct InvalidatorConfig {
    /// Whether to use precise (dependency-aware) invalidation
    pub precise_invalidation: bool,
    /// Whether to collect invalidation statistics
    pub collect_stats: bool,
    /// Maximum depth for transitive invalidation
    pub max_depth: usize,
}

impl Default for InvalidatorConfig {
    fn default() -> Self {
        InvalidatorConfig {
            precise_invalidation: true,
            collect_stats: true,
            max_depth: 1000,
        }
    }
}

/// The invalidator manages cache invalidation with dependency awareness
///
/// Key features:
/// - Precise invalidation: Only invalidate expressions that actually depend on changed data
/// - Batch invalidation: Efficiently invalidate multiple sources at once
/// - Statistics: Track invalidation patterns for optimization
pub struct Invalidator {
    config: InvalidatorConfig,
    stats: Arc<InvalidationStats>,
}

impl Invalidator {
    /// Create a new invalidator with default configuration
    pub fn new() -> Self {
        Invalidator {
            config: InvalidatorConfig::default(),
            stats: Arc::new(InvalidationStats::default()),
        }
    }

    /// Create an invalidator with custom configuration
    pub fn with_config(config: InvalidatorConfig) -> Self {
        Invalidator {
            config,
            stats: Arc::new(InvalidationStats::default()),
        }
    }

    /// Invalidate a single source and all its dependents
    ///
    /// Returns the set of hashes that were invalidated
    pub fn invalidate(
        &self,
        source: &ContentHash,
        cache: &Cache,
        graph: &DependencyGraph,
    ) -> HashSet<ContentHash> {
        self.invalidate_batch(&[source.clone()], cache, graph)
    }

    /// Invalidate multiple sources and all their dependents
    ///
    /// This is more efficient than calling `invalidate` multiple times
    /// because it computes the transitive closure once.
    pub fn invalidate_batch(
        &self,
        sources: &[ContentHash],
        cache: &Cache,
        graph: &DependencyGraph,
    ) -> HashSet<ContentHash> {
        let mut to_invalidate = HashSet::new();

        // Add all sources
        for source in sources {
            to_invalidate.insert(source.clone());
        }

        // If precise invalidation is enabled, compute transitive dependents
        if self.config.precise_invalidation {
            for source in sources {
                let dependents = graph.get_transitive_dependents(source);
                for dep in dependents {
                    to_invalidate.insert(dep);
                }
            }
        }

        // Record statistics
        if self.config.collect_stats {
            let direct_count = sources.len();
            let cascade_count = to_invalidate.len() - direct_count;
            
            self.stats.total.fetch_add(to_invalidate.len() as u64, Ordering::Relaxed);
            self.stats.precise.fetch_add(direct_count as u64, Ordering::Relaxed);
            self.stats.cascaded.fetch_add(cascade_count as u64, Ordering::Relaxed);
        }

        // Remove from cache
        for hash in &to_invalidate {
            cache.remove(hash);
            graph.remove(hash);
        }

        to_invalidate
    }

    /// Invalidate all entries in the cache (full invalidation)
    pub fn invalidate_all(&self, cache: &Cache, graph: &DependencyGraph) {
        cache.clear();
        graph.clear();
    }

    /// Get invalidation statistics
    pub fn stats(&self) -> Arc<InvalidationStats> {
        Arc::clone(&self.stats)
    }

    /// Check if an invalidation is needed based on staleness
    ///
    /// This is a helper for implementing TTL-based invalidation
    /// alongside precise invalidation.
    pub fn should_invalidate(&self, hash: &ContentHash, graph: &DependencyGraph) -> bool {
        // Check if any dependencies have been invalidated
        if let Some(deps) = graph.get_dependencies(hash) {
            for dep in deps {
                if !graph.nodes_contains(&dep) {
                    return true;
                }
            }
        }
        false
    }
}

impl Default for Invalidator {
    fn default() -> Self {
        Self::new()
    }
}

// Extension trait to check if a hash exists in the graph
trait GraphExt {
    fn nodes_contains(&self, hash: &ContentHash) -> bool;
}

impl GraphExt for DependencyGraph {
    fn nodes_contains(&self, hash: &ContentHash) -> bool {
        self.get_dependencies(hash).is_some()
    }
}

/// Invalidation event for logging/debugging
#[derive(Debug, Clone)]
pub struct InvalidationEvent {
    /// The source that triggered invalidation
    pub source: ContentHash,
    /// All hashes that were invalidated
    pub invalidated: HashSet<ContentHash>,
    /// Timestamp of the event
    pub timestamp: std::time::Instant,
}

/// Invalidation listener trait for observability
pub trait InvalidationListener: Send + Sync {
    fn on_invalidate(&self, event: &InvalidationEvent);
}

/// Observable invalidator that notifies listeners
pub struct ObservableInvalidator {
    inner: Invalidator,
    listeners: Vec<Arc<dyn InvalidationListener>>,
}

impl ObservableInvalidator {
    pub fn new() -> Self {
        ObservableInvalidator {
            inner: Invalidator::new(),
            listeners: Vec::new(),
        }
    }

    pub fn add_listener(&mut self, listener: Arc<dyn InvalidationListener>) {
        self.listeners.push(listener);
    }

    pub fn invalidate(
        &self,
        source: &ContentHash,
        cache: &Cache,
        graph: &DependencyGraph,
    ) -> HashSet<ContentHash> {
        let invalidated = self.inner.invalidate(source, cache, graph);

        // Notify listeners
        let event = InvalidationEvent {
            source: source.clone(),
            invalidated: invalidated.clone(),
            timestamp: std::time::Instant::now(),
        };

        for listener in &self.listeners {
            listener.on_invalidate(&event);
        }

        invalidated
    }
}

impl Default for ObservableInvalidator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;
    use crate::value::Value;

    fn setup() -> (Cache, DependencyGraph, Invalidator) {
        (Cache::new(), DependencyGraph::new(), Invalidator::new())
    }

    #[test]
    fn test_invalidate_single() {
        let (cache, graph, invalidator) = setup();

        // Add some data
        let hash = ContentHash::from_bytes(b"test");
        cache.insert(hash.clone(), Value::int(42));

        // Invalidate
        let invalidated = invalidator.invalidate(&hash, &cache, &graph);
        
        assert!(invalidated.contains(&hash));
        assert!(!cache.contains(&hash));
    }

    #[test]
    fn test_invalidate_with_dependents() {
        let (cache, graph, invalidator) = setup();

        // Create dependency chain: A -> B -> C
        let a_expr = Expr::constant(Value::int(1));
        let a_hash = graph.register(&a_expr);
        cache.insert(a_hash.clone(), Value::int(1));

        let b_expr = Expr::apply_named("f", vec![Expr::reference(a_hash.clone())]);
        let b_hash = graph.register(&b_expr);
        cache.insert(b_hash.clone(), Value::int(2));

        let c_expr = Expr::apply_named("g", vec![Expr::reference(b_hash.clone())]);
        let c_hash = graph.register(&c_expr);
        cache.insert(c_hash.clone(), Value::int(3));

        // Invalidate A - should cascade to B and C
        let invalidated = invalidator.invalidate(&a_hash, &cache, &graph);

        assert!(invalidated.contains(&a_hash));
        assert!(invalidated.contains(&b_hash));
        assert!(invalidated.contains(&c_hash));
    }

    #[test]
    fn test_batch_invalidation() {
        let (cache, graph, invalidator) = setup();

        let hashes: Vec<ContentHash> = (0..5)
            .map(|i| {
                let hash = ContentHash::from_bytes(format!("test{}", i).as_bytes());
                cache.insert(hash.clone(), Value::int(i));
                hash
            })
            .collect();

        let invalidated = invalidator.invalidate_batch(&hashes, &cache, &graph);

        assert_eq!(invalidated.len(), 5);
        for hash in &hashes {
            assert!(!cache.contains(hash));
        }
    }

    #[test]
    fn test_invalidation_stats() {
        let (cache, graph, invalidator) = setup();

        let hash = ContentHash::from_bytes(b"test");
        cache.insert(hash.clone(), Value::int(42));

        invalidator.invalidate(&hash, &cache, &graph);

        assert!(invalidator.stats().total.load(Ordering::Relaxed) >= 1);
    }

    #[test]
    fn test_invalidate_all() {
        let (cache, graph, invalidator) = setup();

        // Add some data
        for i in 0..10 {
            let hash = ContentHash::from_bytes(format!("test{}", i).as_bytes());
            cache.insert(hash, Value::int(i));
        }

        assert!(!cache.is_empty());

        invalidator.invalidate_all(&cache, &graph);

        assert!(cache.is_empty());
    }
}
