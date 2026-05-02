//! Merkle tree for checkpoint proof verification.
//!
//! Implements a binary SHA-256 Merkle tree over checkpoint binding commitments.
//! The tree enables O(log n) inclusion proofs for individual checkpoints and
//! O(1) root comparison for entire execution traces.
//!
//! ## Structure
//!
//! - Leaves: checkpoint binding commitments.
//! - Internal nodes: `SHA-256("VCP-MERKLE/" || left || right)`.
//! - Odd-count handling: last leaf is promoted (hashed with itself).
//!
//! ## Proof Verification
//!
//! A Merkle proof consists of sibling hashes along the path from a leaf to
//! the root. Verification recomputes the root and compares.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;

/// A Merkle tree over checkpoint commitments.
///
/// Stores all layers of the tree for proof generation.
/// Layer 0 = leaves, last layer = root.
#[derive(Debug, Clone)]
pub struct MerkleTree {
    /// Tree layers. `layers[0]` = leaves, `layers[layers.len()-1]` = root.
    layers: Vec<Vec<[u8; 32]>>,
}

impl MerkleTree {
    /// Builds a Merkle tree from leaf commitments.
    ///
    /// # Arguments
    ///
    /// * `leaves` — The leaf values (checkpoint binding commitments).
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `leaves` is empty.
    pub fn build(leaves: Vec<[u8; 32]>) -> Result<Self, VCPError> {
        if leaves.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "merkle_tree_build",
            });
        }

        let mut layers = vec![leaves];

        while layers.last().unwrap().len() > 1 {
            let current = layers.last().unwrap();
            let mut next = Vec::with_capacity(current.len().div_ceil(2));

            let mut i = 0;
            while i < current.len() {
                if i + 1 < current.len() {
                    next.push(hash_pair(&current[i], &current[i + 1]));
                } else {
                    // Odd node: hash with itself.
                    next.push(hash_pair(&current[i], &current[i]));
                }
                i += 2;
            }

            layers.push(next);
        }

        Ok(Self { layers })
    }

    /// Returns the Merkle root.
    pub fn root(&self) -> &[u8; 32] {
        &self.layers.last().unwrap()[0]
    }

    /// Returns the number of leaves.
    pub fn leaf_count(&self) -> usize {
        self.layers[0].len()
    }

    /// Returns the tree depth (number of layers including leaves).
    pub fn depth(&self) -> usize {
        self.layers.len()
    }

    /// Generates a Merkle proof for the leaf at `index`.
    ///
    /// The proof is a list of `(sibling_hash, is_left)` pairs, where
    /// `is_left` indicates whether the sibling is on the left side.
    ///
    /// # Errors
    ///
    /// - `VCPError::CanonicalOverflow` if `index >= leaf_count`.
    pub fn proof(&self, index: usize) -> Result<MerkleProof, VCPError> {
        if index >= self.leaf_count() {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "merkle proof index {index} >= leaf count {}",
                    self.leaf_count()
                ),
            });
        }

        let mut siblings = Vec::new();
        let mut idx = index;

        for layer_idx in 0..self.layers.len() - 1 {
            let layer = &self.layers[layer_idx];
            let sibling_idx = if idx % 2 == 0 { idx + 1 } else { idx - 1 };

            let sibling = if sibling_idx < layer.len() {
                layer[sibling_idx]
            } else {
                // Odd node: sibling is self.
                layer[idx]
            };

            let is_left = idx % 2 == 1;
            siblings.push(ProofStep { hash: sibling, is_left });
            idx /= 2;
        }

        Ok(MerkleProof {
            leaf_index: index,
            leaf_value: self.layers[0][index],
            siblings,
            root: *self.root(),
        })
    }
}

/// A single step in a Merkle proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofStep {
    /// The sibling hash at this level.
    pub hash: [u8; 32],
    /// Whether the sibling is on the left (true = sibling is left, current is right).
    pub is_left: bool,
}

/// A Merkle inclusion proof for a specific leaf.
#[derive(Debug, Clone)]
pub struct MerkleProof {
    /// The index of the leaf in the tree.
    leaf_index: usize,
    /// The leaf value.
    leaf_value: [u8; 32],
    /// Proof steps from leaf to root.
    siblings: Vec<ProofStep>,
    /// The expected root.
    root: [u8; 32],
}

impl MerkleProof {
    /// Returns the leaf index.
    pub fn leaf_index(&self) -> usize {
        self.leaf_index
    }

    /// Returns the leaf value.
    pub fn leaf_value(&self) -> &[u8; 32] {
        &self.leaf_value
    }

    /// Returns the proof steps.
    pub fn siblings(&self) -> &[ProofStep] {
        &self.siblings
    }

    /// Returns the expected root.
    pub fn root(&self) -> &[u8; 32] {
        &self.root
    }
}

/// Verifies a Merkle inclusion proof.
///
/// Recomputes the root from the leaf and proof siblings, then compares
/// against the expected root.
///
/// # Arguments
///
/// * `proof` — The Merkle proof to verify.
///
/// # Returns
///
/// `Ok(true)` if the proof is valid, `Ok(false)` if the recomputed root
/// doesn't match the expected root.
pub fn verify_merkle_proof(proof: &MerkleProof) -> Result<bool, VCPError> {
    let mut current = proof.leaf_value;

    for step in &proof.siblings {
        current = if step.is_left {
            hash_pair(&step.hash, &current)
        } else {
            hash_pair(&current, &step.hash)
        };
    }

    Ok(current == proof.root)
}

/// Verifies that a leaf is part of a tree with the given root.
///
/// # Arguments
///
/// * `proof` — The Merkle proof.
/// * `expected_root` — The expected Merkle root to verify against.
///
/// # Returns
///
/// `Ok(true)` if the proof verifies against `expected_root`.
pub fn verify_against_root(
    proof: &MerkleProof,
    expected_root: &[u8; 32],
) -> Result<bool, VCPError> {
    if proof.root() != expected_root {
        return Ok(false);
    }
    verify_merkle_proof(proof)
}

/// Hashes two 32-byte values to produce a Merkle tree internal node.
fn hash_pair(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-MERKLE/");
    hasher.update(left);
    hasher.update(right);
    let result = hasher.finalize();
    let mut output = [0u8; 32];
    output.copy_from_slice(&result);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_leaves(n: usize) -> Vec<[u8; 32]> {
        (0..n).map(|i| {
            let mut leaf = [0u8; 32];
            leaf[0] = i as u8;
            leaf[31] = (i >> 8) as u8;
            leaf
        }).collect()
    }

    #[test]
    fn single_leaf_tree() {
        let leaves = make_leaves(1);
        let tree = MerkleTree::build(leaves.clone()).unwrap();
        assert_eq!(tree.leaf_count(), 1);
        assert_eq!(tree.depth(), 1);
        // Single leaf: root IS the leaf (no hashing needed).
        assert_eq!(tree.root(), &leaves[0]);
    }

    #[test]
    fn two_leaf_tree() {
        let leaves = make_leaves(2);
        let tree = MerkleTree::build(leaves.clone()).unwrap();
        assert_eq!(tree.leaf_count(), 2);
        let expected_root = hash_pair(&leaves[0], &leaves[1]);
        assert_eq!(tree.root(), &expected_root);
    }

    #[test]
    fn four_leaf_tree() {
        let leaves = make_leaves(4);
        let tree = MerkleTree::build(leaves.clone()).unwrap();
        assert_eq!(tree.leaf_count(), 4);
        assert_eq!(tree.depth(), 3); // leaves, internal, root.
        let h01 = hash_pair(&leaves[0], &leaves[1]);
        let h23 = hash_pair(&leaves[2], &leaves[3]);
        let expected_root = hash_pair(&h01, &h23);
        assert_eq!(tree.root(), &expected_root);
    }

    #[test]
    fn three_leaf_tree_odd() {
        let leaves = make_leaves(3);
        let tree = MerkleTree::build(leaves.clone()).unwrap();
        assert_eq!(tree.leaf_count(), 3);
        let h01 = hash_pair(&leaves[0], &leaves[1]);
        let h22 = hash_pair(&leaves[2], &leaves[2]); // Odd: hash with self.
        let expected_root = hash_pair(&h01, &h22);
        assert_eq!(tree.root(), &expected_root);
    }

    #[test]
    fn empty_leaves_rejected() {
        assert!(MerkleTree::build(vec![]).is_err());
    }

    #[test]
    fn root_deterministic() {
        let leaves = make_leaves(5);
        let tree1 = MerkleTree::build(leaves.clone()).unwrap();
        let tree2 = MerkleTree::build(leaves).unwrap();
        assert_eq!(tree1.root(), tree2.root());
    }

    #[test]
    fn root_changes_with_different_leaves() {
        let tree1 = MerkleTree::build(make_leaves(4)).unwrap();
        let mut leaves2 = make_leaves(4);
        leaves2[2][0] = 0xFF;
        let tree2 = MerkleTree::build(leaves2).unwrap();
        assert_ne!(tree1.root(), tree2.root());
    }

    #[test]
    fn proof_for_each_leaf_valid() {
        let tree = MerkleTree::build(make_leaves(8)).unwrap();
        for i in 0..8 {
            let proof = tree.proof(i).unwrap();
            assert!(verify_merkle_proof(&proof).unwrap());
        }
    }

    #[test]
    fn proof_for_odd_tree() {
        let tree = MerkleTree::build(make_leaves(5)).unwrap();
        for i in 0..5 {
            let proof = tree.proof(i).unwrap();
            assert!(
                verify_merkle_proof(&proof).unwrap(),
                "proof for leaf {i} failed"
            );
        }
    }

    #[test]
    fn proof_index_out_of_range() {
        let tree = MerkleTree::build(make_leaves(4)).unwrap();
        assert!(tree.proof(4).is_err());
        assert!(tree.proof(100).is_err());
    }

    #[test]
    fn proof_tampered_leaf_fails() {
        let tree = MerkleTree::build(make_leaves(4)).unwrap();
        let mut proof = tree.proof(1).unwrap();
        // Tamper with the leaf value.
        proof.leaf_value[0] ^= 0xFF;
        assert!(!verify_merkle_proof(&proof).unwrap());
    }

    #[test]
    fn proof_tampered_sibling_fails() {
        let tree = MerkleTree::build(make_leaves(4)).unwrap();
        let mut proof = tree.proof(0).unwrap();
        // Tamper with a sibling.
        proof.siblings[0].hash[0] ^= 0xFF;
        assert!(!verify_merkle_proof(&proof).unwrap());
    }

    #[test]
    fn verify_against_wrong_root() {
        let tree = MerkleTree::build(make_leaves(4)).unwrap();
        let proof = tree.proof(0).unwrap();
        let wrong_root = [0xFF; 32];
        assert!(!verify_against_root(&proof, &wrong_root).unwrap());
    }

    #[test]
    fn verify_against_correct_root() {
        let tree = MerkleTree::build(make_leaves(4)).unwrap();
        let proof = tree.proof(2).unwrap();
        assert!(verify_against_root(&proof, tree.root()).unwrap());
    }

    #[test]
    fn large_tree_proofs_valid() {
        let tree = MerkleTree::build(make_leaves(100)).unwrap();
        // Spot-check several proofs.
        for i in [0, 1, 49, 50, 98, 99] {
            let proof = tree.proof(i).unwrap();
            assert!(
                verify_merkle_proof(&proof).unwrap(),
                "proof for leaf {i} in 100-leaf tree failed"
            );
        }
    }

    #[test]
    fn hash_pair_domain_separated() {
        let a = [1u8; 32];
        let b = [2u8; 32];
        let h = hash_pair(&a, &b);
        // Should not be the same as raw SHA-256(a || b).
        let mut raw_hasher = sha2::Sha256::new();
        raw_hasher.update(a);
        raw_hasher.update(b);
        let raw_result = raw_hasher.finalize();
        let mut raw = [0u8; 32];
        raw.copy_from_slice(&raw_result);
        assert_ne!(h, raw, "Merkle hash should be domain-separated");
    }
}
