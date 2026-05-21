use crate::hash;
use rcva_types::{Commitment, NodeId, RcvaError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MembershipProof {
    pub leaf: NodeId,
    pub leaf_index: usize,
    pub tree_size: usize,
    pub siblings: Vec<Commitment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NeighborWitness {
    pub node_id: NodeId,
    pub proof: MembershipProof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NonMembershipProof {
    EmptySet,
    Present(MembershipProof),
    BeforeFirst {
        successor: NeighborWitness,
    },
    AfterLast {
        predecessor: NeighborWitness,
    },
    Between {
        predecessor: NeighborWitness,
        successor: NeighborWitness,
    },
}

/// Ordered set Merkle tree (sorted unique leaf set).
#[derive(Clone, Debug)]
pub struct OrderedMerkleTree {
    leaves: Vec<NodeId>,
    levels: Vec<Vec<Commitment>>, // level[0] = leaf hashes, last level has one root hash
    root: Commitment,
}

impl OrderedMerkleTree {
    pub fn from_sorted_unique(leaves: Vec<NodeId>) -> Result<Self, RcvaError> {
        if !is_sorted_unique(&leaves) {
            return Err(RcvaError::NonCanonicalClosure);
        }

        if leaves.is_empty() {
            return Ok(Self {
                leaves,
                levels: vec![vec![hash::hash_empty_set()]],
                root: hash::hash_empty_set(),
            });
        }

        let mut levels = Vec::new();
        let mut current: Vec<Commitment> = leaves.iter().map(hash::hash_leaf).collect();
        levels.push(current.clone());

        while current.len() > 1 {
            let mut next = Vec::with_capacity(current.len().div_ceil(2));
            let mut i = 0usize;
            while i < current.len() {
                let left = current[i];
                let right = if i + 1 < current.len() {
                    current[i + 1]
                } else {
                    current[i]
                };
                next.push(hash::hash_internal(&left, &right));
                i += 2;
            }
            current = next.clone();
            levels.push(next);
        }

        let root = current[0];
        Ok(Self {
            leaves,
            levels,
            root,
        })
    }

    pub fn root(&self) -> Commitment {
        self.root
    }

    pub fn leaves(&self) -> &[NodeId] {
        &self.leaves
    }

    pub fn membership_proof(&self, target: &NodeId) -> Option<MembershipProof> {
        let idx = self.leaves.binary_search(target).ok()?;
        Some(self.membership_proof_by_index(idx))
    }

    pub fn membership_proof_by_index(&self, mut idx: usize) -> MembershipProof {
        let tree_size = self.leaves.len();
        let leaf = self.leaves[idx];
        let mut siblings = Vec::new();

        for level in &self.levels {
            if level.len() == 1 {
                break;
            }
            let sib_idx = if idx % 2 == 0 {
                if idx + 1 < level.len() {
                    idx + 1
                } else {
                    idx
                }
            } else {
                idx - 1
            };
            siblings.push(level[sib_idx]);
            idx /= 2;
        }

        MembershipProof {
            leaf,
            leaf_index: self.leaves.binary_search(&leaf).expect("leaf exists"),
            tree_size,
            siblings,
        }
    }

    pub fn non_membership_proof(&self, target: &NodeId) -> NonMembershipProof {
        if self.leaves.is_empty() {
            return NonMembershipProof::EmptySet;
        }

        match self.leaves.binary_search(target) {
            Ok(idx) => NonMembershipProof::Present(self.membership_proof_by_index(idx)),
            Err(pos) if pos == 0 => {
                let succ = self.membership_proof_by_index(0);
                NonMembershipProof::BeforeFirst {
                    successor: NeighborWitness {
                        node_id: succ.leaf,
                        proof: succ,
                    },
                }
            }
            Err(pos) if pos == self.leaves.len() => {
                let pred = self.membership_proof_by_index(self.leaves.len() - 1);
                NonMembershipProof::AfterLast {
                    predecessor: NeighborWitness {
                        node_id: pred.leaf,
                        proof: pred,
                    },
                }
            }
            Err(pos) => {
                let pred = self.membership_proof_by_index(pos - 1);
                let succ = self.membership_proof_by_index(pos);
                NonMembershipProof::Between {
                    predecessor: NeighborWitness {
                        node_id: pred.leaf,
                        proof: pred,
                    },
                    successor: NeighborWitness {
                        node_id: succ.leaf,
                        proof: succ,
                    },
                }
            }
        }
    }

    pub fn verify_membership(root: &Commitment, proof: &MembershipProof) -> bool {
        if proof.tree_size == 0 || proof.leaf_index >= proof.tree_size {
            return false;
        }

        let mut idx = proof.leaf_index;
        let mut current = hash::hash_leaf(&proof.leaf);
        for sibling in &proof.siblings {
            current = if idx % 2 == 0 {
                hash::hash_internal(&current, sibling)
            } else {
                hash::hash_internal(sibling, &current)
            };
            idx /= 2;
        }
        &current == root
    }

    pub fn verify_non_membership(
        root: &Commitment,
        target: &NodeId,
        proof: &NonMembershipProof,
    ) -> bool {
        match proof {
            NonMembershipProof::EmptySet => *root == hash::hash_empty_set(),
            NonMembershipProof::Present(p) => {
                // Present proof can never establish non-membership.
                let _ = p;
                false
            }
            NonMembershipProof::BeforeFirst { successor } => {
                let p = &successor.proof;
                p.leaf_index == 0
                    && p.leaf == successor.node_id
                    && *target < successor.node_id
                    && Self::verify_membership(root, p)
            }
            NonMembershipProof::AfterLast { predecessor } => {
                let p = &predecessor.proof;
                p.tree_size > 0
                    && p.leaf_index + 1 == p.tree_size
                    && p.leaf == predecessor.node_id
                    && predecessor.node_id < *target
                    && Self::verify_membership(root, p)
            }
            NonMembershipProof::Between {
                predecessor,
                successor,
            } => {
                let p1 = &predecessor.proof;
                let p2 = &successor.proof;

                p1.tree_size == p2.tree_size
                    && p2.leaf_index == p1.leaf_index + 1
                    && p1.leaf == predecessor.node_id
                    && p2.leaf == successor.node_id
                    && predecessor.node_id < *target
                    && *target < successor.node_id
                    && Self::verify_membership(root, p1)
                    && Self::verify_membership(root, p2)
            }
        }
    }
}

fn is_sorted_unique(ids: &[NodeId]) -> bool {
    ids.windows(2).all(|w| w[0] < w[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[u64]) -> Vec<NodeId> {
        v.iter().map(|x| NodeId::from_u64(*x)).collect()
    }

    #[test]
    fn test_membership_and_non_membership() {
        let tree = OrderedMerkleTree::from_sorted_unique(ids(&[1, 3, 5, 7, 9])).unwrap();
        let root = tree.root();

        let mp = tree.membership_proof(&NodeId::from_u64(5)).unwrap();
        assert!(OrderedMerkleTree::verify_membership(&root, &mp));

        let nmp = tree.non_membership_proof(&NodeId::from_u64(6));
        assert!(OrderedMerkleTree::verify_non_membership(
            &root,
            &NodeId::from_u64(6),
            &nmp
        ));
    }

    #[test]
    fn test_non_membership_boundaries() {
        let tree = OrderedMerkleTree::from_sorted_unique(ids(&[10, 20, 30])).unwrap();
        let root = tree.root();

        let left = tree.non_membership_proof(&NodeId::from_u64(1));
        assert!(OrderedMerkleTree::verify_non_membership(
            &root,
            &NodeId::from_u64(1),
            &left
        ));

        let right = tree.non_membership_proof(&NodeId::from_u64(99));
        assert!(OrderedMerkleTree::verify_non_membership(
            &root,
            &NodeId::from_u64(99),
            &right
        ));
    }

    #[test]
    fn test_empty_tree_non_membership() {
        let tree = OrderedMerkleTree::from_sorted_unique(vec![]).unwrap();
        let proof = tree.non_membership_proof(&NodeId::from_u64(1));
        assert!(matches!(proof, NonMembershipProof::EmptySet));
        assert!(OrderedMerkleTree::verify_non_membership(
            &tree.root(),
            &NodeId::from_u64(1),
            &proof
        ));
    }
}
