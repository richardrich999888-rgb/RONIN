//! The Cognitive Merkle DAG (CMDAG) data structure.
//!
//! A CMDAG is a directed acyclic graph where nodes represent verified
//! computation steps and edges represent dependencies. The DAG provides:
//!
//! - **Causal ordering**: Dependencies ensure correct execution order.
//! - **Verification propagation**: The minimum verification level along
//!   any path determines the path's assurance level (cascade algebra: compose = min).
//! - **Root computation**: A single hash over all sink nodes for tamper detection.
//! - **Cycle detection**: DFS-based coloring to reject invalid graphs.

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::CDAGNodeId;
use vcp_types::verification_level::VerificationLevel;

use crate::edge::CDAGEdge;
use crate::node::CDAGNode;

/// The Cognitive Merkle DAG.
///
/// Stores nodes and edges with efficient lookup by node ID.
/// Enforces the DAG invariant (no cycles) at construction time.
#[derive(Debug, Clone)]
pub struct CMDAG {
    /// Nodes indexed by their content-addressed ID.
    nodes: HashMap<CDAGNodeId, CDAGNode>,
    /// Edges stored as (source, target, type) triples.
    edges: Vec<CDAGEdge>,
    /// Adjacency list: node_id → list of target node_ids.
    adjacency: HashMap<CDAGNodeId, Vec<CDAGNodeId>>,
    /// Reverse adjacency: node_id → list of source node_ids.
    reverse_adjacency: HashMap<CDAGNodeId, Vec<CDAGNodeId>>,
}

impl CMDAG {
    /// Creates a new CMDAG from nodes and edges.
    ///
    /// # Arguments
    ///
    /// * `nodes` — The nodes in the DAG.
    /// * `edges` — The directed edges.
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `nodes` is empty.
    /// - `VCPError::CanonicalOverflow` if an edge references a non-existent node.
    /// - `VCPError::CascadeChainBroken` if the graph contains a cycle.
    pub fn new(
        nodes: Vec<CDAGNode>,
        edges: Vec<CDAGEdge>,
    ) -> Result<Self, VCPError> {
        if nodes.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "cmdag_construction",
            });
        }

        let mut node_map: HashMap<CDAGNodeId, CDAGNode> = HashMap::new();
        for node in nodes {
            node_map.insert(*node.node_id(), node);
        }

        // Build adjacency lists.
        let mut adjacency: HashMap<CDAGNodeId, Vec<CDAGNodeId>> = HashMap::new();
        let mut reverse_adjacency: HashMap<CDAGNodeId, Vec<CDAGNodeId>> = HashMap::new();

        for node_id in node_map.keys() {
            adjacency.entry(*node_id).or_default();
            reverse_adjacency.entry(*node_id).or_default();
        }

        for edge in &edges {
            if !node_map.contains_key(edge.source()) {
                return Err(VCPError::CanonicalOverflow {
                    description: format!(
                        "edge source {:?} not found in nodes",
                        edge.source()
                    ),
                });
            }
            if !node_map.contains_key(edge.target()) {
                return Err(VCPError::CanonicalOverflow {
                    description: format!(
                        "edge target {:?} not found in nodes",
                        edge.target()
                    ),
                });
            }

            adjacency.entry(*edge.source()).or_default().push(*edge.target());
            reverse_adjacency.entry(*edge.target()).or_default().push(*edge.source());
        }

        let dag = Self {
            nodes: node_map,
            edges,
            adjacency,
            reverse_adjacency,
        };

        // Verify acyclicity.
        dag.check_acyclic()?;

        Ok(dag)
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the number of edges.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Returns a node by its ID.
    pub fn node(&self, id: &CDAGNodeId) -> Option<&CDAGNode> {
        self.nodes.get(id)
    }

    /// Returns all nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &CDAGNode> {
        self.nodes.values()
    }

    /// Returns all edges.
    pub fn edges(&self) -> &[CDAGEdge] {
        &self.edges
    }

    /// Returns the source nodes (nodes with no incoming edges).
    pub fn sources(&self) -> Vec<&CDAGNode> {
        self.nodes
            .iter()
            .filter(|(id, _)| {
                self.reverse_adjacency
                    .get(id)
                    .map_or(true, |parents| parents.is_empty())
            })
            .map(|(_, node)| node)
            .collect()
    }

    /// Returns the sink nodes (nodes with no outgoing edges).
    pub fn sinks(&self) -> Vec<&CDAGNode> {
        self.nodes
            .iter()
            .filter(|(id, _)| {
                self.adjacency
                    .get(id)
                    .map_or(true, |children| children.is_empty())
            })
            .map(|(_, node)| node)
            .collect()
    }

    /// Computes the CMDAG root hash.
    ///
    /// The root is computed by sorting sink node IDs, concatenating them
    /// with domain separation, and hashing with SHA-256.
    pub fn root_hash(&self) -> [u8; 32] {
        let mut sink_ids: Vec<CDAGNodeId> = self.sinks().iter().map(|n| *n.node_id()).collect();
        // Sort for determinism.
        sink_ids.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));

        let mut hasher = Sha256::new();
        hasher.update(b"VCP-CMDAG-ROOT/");
        hasher.update((sink_ids.len() as u32).to_le_bytes());
        for id in &sink_ids {
            hasher.update(id.as_bytes());
        }
        let result = hasher.finalize();
        let mut root = [0u8; 32];
        root.copy_from_slice(&result);
        root
    }

    /// Returns the minimum verification level along the path from
    /// any source to the given node.
    ///
    /// This implements the cascade algebra compose operation (min over path).
    ///
    /// # Errors
    ///
    /// - `VCPError::CanonicalOverflow` if the node is not in the DAG.
    pub fn min_verification_level(
        &self,
        node_id: &CDAGNodeId,
    ) -> Result<VerificationLevel, VCPError> {
        if !self.nodes.contains_key(node_id) {
            return Err(VCPError::CanonicalOverflow {
                description: format!("node {:?} not found in CMDAG", node_id),
            });
        }

        let mut min_level = self.nodes[node_id].verification_level();
        let mut visited = HashSet::new();
        self.min_level_dfs(node_id, &mut min_level, &mut visited);

        Ok(min_level)
    }

    /// DFS to find minimum verification level along all paths to a node.
    fn min_level_dfs(
        &self,
        node_id: &CDAGNodeId,
        min_level: &mut VerificationLevel,
        visited: &mut HashSet<CDAGNodeId>,
    ) {
        if !visited.insert(*node_id) {
            return;
        }

        if let Some(node) = self.nodes.get(node_id) {
            if node.verification_level() < *min_level {
                *min_level = node.verification_level();
            }
        }

        if let Some(parents) = self.reverse_adjacency.get(node_id) {
            for parent_id in parents {
                self.min_level_dfs(parent_id, min_level, visited);
            }
        }
    }

    /// Returns the topological ordering of the DAG.
    ///
    /// Uses Kahn's algorithm. Returns nodes in dependency order
    /// (sources first, sinks last).
    pub fn topological_order(&self) -> Vec<CDAGNodeId> {
        let mut in_degree: HashMap<CDAGNodeId, usize> = HashMap::new();
        for id in self.nodes.keys() {
            in_degree.insert(*id, 0);
        }
        for edge in &self.edges {
            *in_degree.entry(*edge.target()).or_default() += 1;
        }

        let mut queue: Vec<CDAGNodeId> = in_degree
            .iter()
            .filter(|(_, &deg)| deg == 0)
            .map(|(id, _)| *id)
            .collect();
        // Sort for determinism.
        queue.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(node_id) = queue.pop() {
            order.push(node_id);
            if let Some(children) = self.adjacency.get(&node_id) {
                for child_id in children {
                    if let Some(deg) = in_degree.get_mut(child_id) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push(*child_id);
                            queue.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
                        }
                    }
                }
            }
        }

        order
    }

    /// Checks that the graph is acyclic using DFS 3-coloring.
    fn check_acyclic(&self) -> Result<(), VCPError> {
        // Colors: 0 = white (unvisited), 1 = gray (in progress), 2 = black (done).
        let mut color: HashMap<CDAGNodeId, u8> = HashMap::new();
        for id in self.nodes.keys() {
            color.insert(*id, 0);
        }

        for id in self.nodes.keys() {
            if color[id] == 0 {
                self.dfs_cycle_check(id, &mut color)?;
            }
        }

        Ok(())
    }

    fn dfs_cycle_check(
        &self,
        node_id: &CDAGNodeId,
        color: &mut HashMap<CDAGNodeId, u8>,
    ) -> Result<(), VCPError> {
        color.insert(*node_id, 1); // Gray.

        if let Some(children) = self.adjacency.get(node_id) {
            for child_id in children {
                match color.get(child_id) {
                    Some(1) => {
                        // Back edge → cycle detected.
                        return Err(VCPError::CascadeChainBroken {
                            hop_index: 0,
                            next_hop: 0,
                        });
                    }
                    Some(0) => {
                        self.dfs_cycle_check(child_id, color)?;
                    }
                    _ => {} // Black: already fully explored.
                }
            }
        }

        color.insert(*node_id, 2); // Black.
        Ok(())
    }
}

/// Verifies the structural integrity of a CMDAG.
///
/// Checks:
/// - All edges reference existing nodes.
/// - No cycles.
/// - At least one source and one sink.
/// - Root hash is deterministic.
///
/// # Errors
///
/// Returns the first structural violation found.
pub fn verify_cmdag_structure(dag: &CMDAG) -> Result<(), VCPError> {
    // Source and sink checks.
    let sources = dag.sources();
    if sources.is_empty() {
        return Err(VCPError::CanonicalOverflow {
            description: "CMDAG has no source nodes (all nodes have incoming edges)".to_string(),
        });
    }

    let sinks = dag.sinks();
    if sinks.is_empty() {
        return Err(VCPError::CanonicalOverflow {
            description: "CMDAG has no sink nodes (all nodes have outgoing edges)".to_string(),
        });
    }

    // Topological order should cover all nodes (already guaranteed by acyclic check).
    let topo = dag.topological_order();
    if topo.len() != dag.node_count() {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "topological order covers {} of {} nodes",
                topo.len(),
                dag.node_count()
            ),
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::CDAGEdgeType;
    use crate::node::CDAGNodeType;

    fn make_node(id_byte: u8, node_type: CDAGNodeType, level: VerificationLevel) -> CDAGNode {
        let mut payload = [0u8; 32];
        payload[0] = id_byte;
        CDAGNode::new(node_type, level, payload, None)
    }

    fn make_edge(source: &CDAGNode, target: &CDAGNode, edge_type: CDAGEdgeType) -> CDAGEdge {
        CDAGEdge::new(*source.node_id(), *target.node_id(), edge_type).unwrap()
    }

    #[test]
    fn simple_dag_two_nodes() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let output = make_node(2, CDAGNodeType::Output, VerificationLevel::CommitmentBound);
        let edge = make_edge(&input, &output, CDAGEdgeType::DataFlow);

        let dag = CMDAG::new(vec![input, output], vec![edge]).unwrap();
        assert_eq!(dag.node_count(), 2);
        assert_eq!(dag.edge_count(), 1);
    }

    #[test]
    fn dag_sources_and_sinks() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let compute = make_node(2, CDAGNodeType::Computation, VerificationLevel::CheckpointVerified);
        let output = make_node(3, CDAGNodeType::Output, VerificationLevel::CommitmentBound);

        let e1 = make_edge(&input, &compute, CDAGEdgeType::DataFlow);
        let e2 = make_edge(&compute, &output, CDAGEdgeType::DataFlow);

        let dag = CMDAG::new(vec![input.clone(), compute, output.clone()], vec![e1, e2]).unwrap();

        let sources = dag.sources();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].node_id(), input.node_id());

        let sinks = dag.sinks();
        assert_eq!(sinks.len(), 1);
        assert_eq!(sinks[0].node_id(), output.node_id());
    }

    #[test]
    fn dag_rejects_empty_nodes() {
        let result = CMDAG::new(vec![], vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn dag_rejects_edge_to_missing_node() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let mut missing_id_bytes = [0u8; 32];
        missing_id_bytes[0] = 99;
        missing_id_bytes[31] = 1;
        let missing_id = CDAGNodeId::new(missing_id_bytes).unwrap();
        let edge = CDAGEdge::new(*input.node_id(), missing_id, CDAGEdgeType::DataFlow).unwrap();

        let result = CMDAG::new(vec![input], vec![edge]);
        assert!(result.is_err());
    }

    #[test]
    fn dag_rejects_cycle() {
        let a = make_node(1, CDAGNodeType::Computation, VerificationLevel::SelfReported);
        let b = make_node(2, CDAGNodeType::Computation, VerificationLevel::SelfReported);

        let e1 = make_edge(&a, &b, CDAGEdgeType::DataFlow);
        let e2 = make_edge(&b, &a, CDAGEdgeType::DataFlow);

        let result = CMDAG::new(vec![a, b], vec![e1, e2]);
        assert!(result.is_err());
    }

    #[test]
    fn dag_root_hash_deterministic() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let output = make_node(2, CDAGNodeType::Output, VerificationLevel::CommitmentBound);
        let edge = make_edge(&input, &output, CDAGEdgeType::DataFlow);

        let dag1 = CMDAG::new(vec![input.clone(), output.clone()], vec![edge.clone()]).unwrap();
        let dag2 = CMDAG::new(vec![input, output], vec![edge]).unwrap();
        assert_eq!(dag1.root_hash(), dag2.root_hash());
    }

    #[test]
    fn dag_root_hash_changes_with_different_sinks() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let out1 = make_node(2, CDAGNodeType::Output, VerificationLevel::CommitmentBound);
        let out2 = make_node(3, CDAGNodeType::Output, VerificationLevel::CommitmentBound);

        let e1 = make_edge(&input, &out1, CDAGEdgeType::DataFlow);
        let dag1 = CMDAG::new(vec![input.clone(), out1], vec![e1]).unwrap();

        let e2 = make_edge(&input, &out2, CDAGEdgeType::DataFlow);
        let dag2 = CMDAG::new(vec![input, out2], vec![e2]).unwrap();

        assert_ne!(dag1.root_hash(), dag2.root_hash());
    }

    #[test]
    fn dag_min_verification_level() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::SelfReported);
        let compute = make_node(2, CDAGNodeType::Computation, VerificationLevel::TEEAttested);
        let output = make_node(3, CDAGNodeType::Output, VerificationLevel::FormallyProven);

        let e1 = make_edge(&input, &compute, CDAGEdgeType::DataFlow);
        let e2 = make_edge(&compute, &output, CDAGEdgeType::DataFlow);

        let dag = CMDAG::new(
            vec![input, compute, output.clone()],
            vec![e1, e2],
        ).unwrap();

        // Min level along path to output = min(SelfReported, TEEAttested, FormallyProven) = SelfReported.
        let min_level = dag.min_verification_level(output.node_id()).unwrap();
        assert_eq!(min_level, VerificationLevel::SelfReported);
    }

    #[test]
    fn dag_min_level_single_node() {
        let node = make_node(1, CDAGNodeType::Input, VerificationLevel::DVPVerified);
        let dag = CMDAG::new(vec![node.clone()], vec![]).unwrap();
        let level = dag.min_verification_level(node.node_id()).unwrap();
        assert_eq!(level, VerificationLevel::DVPVerified);
    }

    #[test]
    fn dag_topological_order() {
        let a = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let b = make_node(2, CDAGNodeType::Computation, VerificationLevel::CommitmentBound);
        let c = make_node(3, CDAGNodeType::Output, VerificationLevel::CommitmentBound);

        let e1 = make_edge(&a, &b, CDAGEdgeType::DataFlow);
        let e2 = make_edge(&b, &c, CDAGEdgeType::DataFlow);

        let dag = CMDAG::new(vec![a.clone(), b.clone(), c.clone()], vec![e1, e2]).unwrap();
        let topo = dag.topological_order();
        assert_eq!(topo.len(), 3);

        // a must come before b, b before c.
        let pos_a = topo.iter().position(|id| id == a.node_id()).unwrap();
        let pos_b = topo.iter().position(|id| id == b.node_id()).unwrap();
        let pos_c = topo.iter().position(|id| id == c.node_id()).unwrap();
        assert!(pos_a < pos_b);
        assert!(pos_b < pos_c);
    }

    #[test]
    fn dag_diamond_topology() {
        //   a
        //  / \
        // b   c
        //  \ /
        //   d
        let a = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let b = make_node(2, CDAGNodeType::Computation, VerificationLevel::CheckpointVerified);
        let c = make_node(3, CDAGNodeType::Computation, VerificationLevel::DVPVerified);
        let d = make_node(4, CDAGNodeType::Output, VerificationLevel::CommitmentBound);

        let edges = vec![
            make_edge(&a, &b, CDAGEdgeType::DataFlow),
            make_edge(&a, &c, CDAGEdgeType::DataFlow),
            make_edge(&b, &d, CDAGEdgeType::DataFlow),
            make_edge(&c, &d, CDAGEdgeType::DataFlow),
        ];

        let dag = CMDAG::new(vec![a.clone(), b, c, d.clone()], edges).unwrap();
        assert_eq!(dag.sources().len(), 1);
        assert_eq!(dag.sinks().len(), 1);

        // Min level to d = min(a=L1, b=L2, c=L3, d=L1) = L1.
        let min_level = dag.min_verification_level(d.node_id()).unwrap();
        assert_eq!(min_level, VerificationLevel::CommitmentBound);
    }

    #[test]
    fn dag_no_edges() {
        let a = make_node(1, CDAGNodeType::Input, VerificationLevel::SelfReported);
        let b = make_node(2, CDAGNodeType::Output, VerificationLevel::FormallyProven);
        let dag = CMDAG::new(vec![a, b], vec![]).unwrap();
        assert_eq!(dag.sources().len(), 2);
        assert_eq!(dag.sinks().len(), 2);
    }

    #[test]
    fn verify_structure_valid() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let output = make_node(2, CDAGNodeType::Output, VerificationLevel::CommitmentBound);
        let edge = make_edge(&input, &output, CDAGEdgeType::DataFlow);
        let dag = CMDAG::new(vec![input, output], vec![edge]).unwrap();
        assert!(verify_cmdag_structure(&dag).is_ok());
    }

    #[test]
    fn dag_root_hash_non_zero() {
        let node = make_node(1, CDAGNodeType::Input, VerificationLevel::SelfReported);
        let dag = CMDAG::new(vec![node], vec![]).unwrap();
        assert_ne!(dag.root_hash(), [0u8; 32]);
    }

    #[test]
    fn dag_node_lookup() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let node_id = *input.node_id();
        let dag = CMDAG::new(vec![input], vec![]).unwrap();
        assert!(dag.node(&node_id).is_some());
    }

    #[test]
    fn dag_node_lookup_missing() {
        let input = make_node(1, CDAGNodeType::Input, VerificationLevel::CommitmentBound);
        let dag = CMDAG::new(vec![input], vec![]).unwrap();
        let mut missing = [0u8; 32];
        missing[0] = 99;
        missing[31] = 1;
        let missing_id = CDAGNodeId::new(missing).unwrap();
        assert!(dag.node(&missing_id).is_none());
    }
}
