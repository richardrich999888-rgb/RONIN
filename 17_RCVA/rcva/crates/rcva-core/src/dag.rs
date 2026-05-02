use crate::merkle::OrderedMerkleTree;
use rcva_types::{NodeId, NodeRecord, RcvaError};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeIssuanceWitness {
    pub ordered_ancestors: Vec<NodeId>,
}

#[derive(Clone, Debug)]
struct NodeState {
    record: NodeRecord,
    ordered_ancestors: Vec<NodeId>,
}

/// Minimal deterministic derivation DAG for RCVA issuance.
#[derive(Default)]
pub struct DerivationDag {
    nodes: BTreeMap<NodeId, NodeState>,
}

impl DerivationDag {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn issue_root(&mut self, node_id: NodeId, version: u32) -> Result<NodeRecord, RcvaError> {
        if self.nodes.contains_key(&node_id) {
            return Err(RcvaError::NodeAlreadyExists);
        }

        let ordered_ancestors = vec![node_id];
        let tree = OrderedMerkleTree::from_sorted_unique(ordered_ancestors.clone())?;
        let record = NodeRecord {
            node_id,
            parent_ids: vec![],
            ancestor_commitment: tree.root(),
            depth: 0,
            version,
        };

        self.nodes.insert(
            node_id,
            NodeState {
                record: record.clone(),
                ordered_ancestors,
            },
        );

        Ok(record)
    }

    pub fn derive_node(
        &mut self,
        node_id: NodeId,
        parent_ids: Vec<NodeId>,
        version: u32,
    ) -> Result<NodeRecord, RcvaError> {
        if self.nodes.contains_key(&node_id) {
            return Err(RcvaError::NodeAlreadyExists);
        }
        if parent_ids.is_empty() {
            return Err(RcvaError::EmptyParents);
        }
        if !is_sorted_unique(&parent_ids) {
            return Err(RcvaError::NonCanonicalParents);
        }
        if parent_ids.binary_search(&node_id).is_ok() {
            return Err(RcvaError::CycleDetected);
        }

        let mut max_depth = 0u32;
        let mut closure = BTreeSet::new();
        closure.insert(node_id); // Invariant: self is always in ancestor closure.

        for parent in &parent_ids {
            let parent_state = self
                .nodes
                .get(parent)
                .ok_or(RcvaError::ParentNotFound(*parent))?;
            max_depth = max_depth.max(parent_state.record.depth);

            if parent_state
                .ordered_ancestors
                .binary_search(&node_id)
                .is_ok()
            {
                return Err(RcvaError::CycleDetected);
            }

            for anc in &parent_state.ordered_ancestors {
                closure.insert(*anc);
            }
        }

        let ordered_ancestors: Vec<NodeId> = closure.into_iter().collect();
        let tree = OrderedMerkleTree::from_sorted_unique(ordered_ancestors.clone())?;

        let record = NodeRecord {
            node_id,
            parent_ids,
            ancestor_commitment: tree.root(),
            depth: max_depth + 1,
            version,
        };

        self.nodes.insert(
            node_id,
            NodeState {
                record: record.clone(),
                ordered_ancestors,
            },
        );

        Ok(record)
    }

    pub fn get_record(&self, node_id: &NodeId) -> Option<&NodeRecord> {
        self.nodes.get(node_id).map(|s| &s.record)
    }

    pub fn issuance_witness(&self, node_id: &NodeId) -> Option<NodeIssuanceWitness> {
        self.nodes.get(node_id).map(|s| NodeIssuanceWitness {
            ordered_ancestors: s.ordered_ancestors.clone(),
        })
    }
}

fn is_sorted_unique(ids: &[NodeId]) -> bool {
    ids.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_parent_depth_and_closure() {
        let mut dag = DerivationDag::new();
        let root = NodeId::from_u64(1);
        let child = NodeId::from_u64(2);

        let r = dag.issue_root(root, 1).unwrap();
        assert_eq!(r.depth, 0);

        let c = dag.derive_node(child, vec![root], 1).unwrap();
        assert_eq!(c.depth, 1);

        let w = dag.issuance_witness(&child).unwrap();
        assert_eq!(w.ordered_ancestors, vec![root, child]);
    }

    #[test]
    fn test_non_canonical_parents_rejected() {
        let mut dag = DerivationDag::new();
        let p1 = NodeId::from_u64(1);
        let p2 = NodeId::from_u64(2);
        let child = NodeId::from_u64(9);

        dag.issue_root(p1, 1).unwrap();
        dag.issue_root(p2, 1).unwrap();

        let err = dag.derive_node(child, vec![p2, p1], 1).unwrap_err();
        assert_eq!(err, RcvaError::NonCanonicalParents);
    }
}
