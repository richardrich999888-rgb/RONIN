use sha2::{Sha256, Digest};

/// A simple binary Merkle Tree implementation for operation auditability
#[derive(Debug, Clone)]
pub struct MerkleTree {
    pub nodes: Vec<[u8; 32]>,
    pub leaf_count: usize,
}

impl MerkleTree {
    /// Create a new Merkle Tree from a list of operation IDs
    pub fn new(leaves: &[[u8; 32]]) -> Self {
        if leaves.is_empty() {
            return Self {
                nodes: vec![[0u8; 32]],
                leaf_count: 0,
            };
        }

        let mut current_level = leaves.to_vec();
        let mut all_nodes = Vec::new();
        
        all_nodes.extend_from_slice(&current_level);

        while current_level.len() > 1 {
            let mut next_level = Vec::new();
            for i in (0..current_level.len()).step_by(2) {
                let left = current_level[i];
                let right = if i + 1 < current_level.len() {
                    current_level[i + 1]
                } else {
                    left // Duplicate last leaf if odd
                };

                let mut hasher = Sha256::new();
                hasher.update(&left);
                hasher.update(&right);
                let parent: [u8; 32] = hasher.finalize().into();
                next_level.push(parent);
            }
            all_nodes.extend_from_slice(&next_level);
            current_level = next_level;
        }

        Self {
            nodes: all_nodes,
            leaf_count: leaves.len(),
        }
    }

    /// Get the Merkle Root hash
    pub fn root(&self) -> [u8; 32] {
        *self.nodes.last().unwrap_or(&[0u8; 32])
    }

    /// Generate an inclusion proof for a leaf at index `i`
    pub fn get_proof(&self, mut index: usize) -> Vec<([u8; 32], bool)> {
        let mut proof = Vec::new();
        let mut level_start = 0;
        let mut level_size = self.leaf_count;

        while level_size > 1 {
            let is_right = index % 2 == 1;
            let sibling_index = if is_right { index - 1 } else { index + 1 };
            
            let sibling_node = if sibling_index < level_size {
                self.nodes[level_start + sibling_index]
            } else {
                self.nodes[level_start + index] // Duplicate last if odd
            };

            proof.push((sibling_node, is_right)); // sibling is left if current is right
            
            level_start += level_size;
            index /= 2;
            level_size = (level_size + 1) / 2;
        }

        proof
    }

    /// Verify a proof that `leaf` is included in `root`
    pub fn verify_proof(leaf: &[u8; 32], proof: &[([u8; 32], bool)], root: &[u8; 32]) -> bool {
        let mut current = *leaf;

        for (sibling, is_sibling_left) in proof {
            let mut hasher = Sha256::new();
            if *is_sibling_left {
                hasher.update(sibling);
                hasher.update(&current);
            } else {
                hasher.update(&current);
                hasher.update(sibling);
            }
            current = hasher.finalize().into();
        }

        &current == root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merkle_tree_basics() {
        let leaves = [
            [1u8; 32],
            [2u8; 32],
            [3u8; 32],
            [4u8; 32],
            [5u8; 32],
        ];

        let tree = MerkleTree::new(&leaves);
        let root = tree.root();

        for (i, leaf) in leaves.iter().enumerate() {
            let proof = tree.get_proof(i);
            assert!(MerkleTree::verify_proof(leaf, &proof, &root), "Proof failed for index {}", i);
        }

        // Test invalid leaf
        let invalid_leaf = [0u8; 32];
        let proof = tree.get_proof(0);
        assert!(!MerkleTree::verify_proof(&invalid_leaf, &proof, &root));
    }
}
