//! Binary Merkle tree for PRISM lineage and committee proofs.
//!
//! Uses the Hasher port for SHA3-256 hashing (RULE 7: no external deps).
//! Domain separation prevents second-preimage attacks:
//! - Leaf hash: H(0x00 || leaf_data)
//! - Internal hash: H(0x01 || left || right)

use crate::ports::Hasher;
use prism_types::crypto::Hash256;
use prism_types::lineage::MerkleProof;

/// Domain separation prefix for leaf nodes.
const LEAF_PREFIX: u8 = 0x00;
/// Domain separation prefix for internal nodes.
const INTERNAL_PREFIX: u8 = 0x01;

/// Computes the Merkle root of a list of leaf data items.
///
/// Uses a balanced binary tree with domain-separated hashing.
/// Empty input returns all-zero hash. Single leaf returns its leaf hash.
///
/// # Arguments
/// * `leaves` - Raw data for each leaf (will be hashed with leaf prefix)
/// * `hasher` - SHA3-256 hasher (injected via port)
///
/// # Returns
/// The 32-byte Merkle root.
pub fn merkle_root(leaves: &[Vec<u8>], hasher: &dyn Hasher) -> Hash256 {
    if leaves.is_empty() {
        return [0u8; 32];
    }

    // Hash each leaf with domain separation
    let mut current_level: Vec<Hash256> =
        leaves.iter().map(|data| hash_leaf(data, hasher)).collect();

    // Build tree bottom-up
    while current_level.len() > 1 {
        let mut next_level = Vec::new();
        let mut i = 0;
        while i < current_level.len() {
            if i + 1 < current_level.len() {
                next_level.push(hash_internal(
                    &current_level[i],
                    &current_level[i + 1],
                    hasher,
                ));
            } else {
                // Odd node: promote it (hash with itself)
                next_level.push(hash_internal(&current_level[i], &current_level[i], hasher));
            }
            i += 2;
        }
        current_level = next_level;
    }

    current_level[0]
}

/// Generates a Merkle inclusion proof for a specific leaf.
///
/// # Arguments
/// * `leaves` - All leaf data items
/// * `leaf_index` - Index of the leaf to prove
/// * `hasher` - SHA3-256 hasher
///
/// # Returns
/// A MerkleProof containing sibling hashes and path directions, or None if index is invalid.
pub fn merkle_proof(
    leaves: &[Vec<u8>],
    leaf_index: usize,
    hasher: &dyn Hasher,
) -> Option<MerkleProof> {
    if leaf_index >= leaves.len() || leaves.is_empty() {
        return None;
    }

    let root = merkle_root(leaves, hasher);

    // Hash all leaves
    let mut current_level: Vec<Hash256> =
        leaves.iter().map(|data| hash_leaf(data, hasher)).collect();

    let mut siblings = Vec::new();
    let mut path_directions = Vec::new();
    let mut index = leaf_index;

    // Walk up the tree, collecting siblings
    while current_level.len() > 1 {
        let sibling_index = if index.is_multiple_of(2) {
            index + 1
        } else {
            index - 1
        };

        let sibling = if sibling_index < current_level.len() {
            current_level[sibling_index]
        } else {
            // Odd node at end: sibling is self
            current_level[index]
        };

        siblings.push(sibling);
        path_directions.push(index.is_multiple_of(2)); // true = we're on the left, sibling is right

        // Rebuild next level
        let mut next_level = Vec::new();
        let mut i = 0;
        while i < current_level.len() {
            if i + 1 < current_level.len() {
                next_level.push(hash_internal(
                    &current_level[i],
                    &current_level[i + 1],
                    hasher,
                ));
            } else {
                next_level.push(hash_internal(&current_level[i], &current_level[i], hasher));
            }
            i += 2;
        }
        current_level = next_level;
        index /= 2;
    }

    Some(MerkleProof {
        leaf_index,
        siblings,
        path_directions,
        root,
    })
}

/// Verifies a Merkle inclusion proof.
///
/// Recomputes the root from the leaf data and proof siblings, then compares
/// against the expected root.
///
/// # Arguments
/// * `leaf_data` - The raw leaf data being proved
/// * `proof` - The Merkle proof to verify
/// * `hasher` - SHA3-256 hasher
///
/// # Returns
/// `true` if the proof is valid (recomputed root matches proof root).
pub fn verify_merkle_proof(leaf_data: &[u8], proof: &MerkleProof, hasher: &dyn Hasher) -> bool {
    if proof.siblings.len() != proof.path_directions.len() {
        return false;
    }

    let mut current = hash_leaf(leaf_data, hasher);

    for i in 0..proof.siblings.len() {
        if proof.path_directions[i] {
            // We're on the left, sibling is on the right
            current = hash_internal(&current, &proof.siblings[i], hasher);
        } else {
            // We're on the right, sibling is on the left
            current = hash_internal(&proof.siblings[i], &current, hasher);
        }
    }

    current == proof.root
}

/// Extends a Merkle tree by appending a new leaf.
///
/// Returns the new root and the complete set of leaves (original + new).
///
/// # Arguments
/// * `existing_leaves` - Current leaf data items
/// * `new_leaf` - Data for the new leaf to append
/// * `hasher` - SHA3-256 hasher
///
/// # Returns
/// The new Merkle root after appending the leaf.
pub fn extend_tree(existing_leaves: &[Vec<u8>], new_leaf: Vec<u8>, hasher: &dyn Hasher) -> Hash256 {
    let mut all_leaves = existing_leaves.to_vec();
    all_leaves.push(new_leaf);
    merkle_root(&all_leaves, hasher)
}

/// Hashes a leaf node with domain separation: H(0x00 || data).
fn hash_leaf(data: &[u8], hasher: &dyn Hasher) -> Hash256 {
    let mut prefixed = Vec::with_capacity(1 + data.len());
    prefixed.push(LEAF_PREFIX);
    prefixed.extend_from_slice(data);
    hasher.hash(&prefixed)
}

/// Hashes an internal node with domain separation: H(0x01 || left || right).
fn hash_internal(left: &Hash256, right: &Hash256, hasher: &dyn Hasher) -> Hash256 {
    let mut prefixed = Vec::with_capacity(1 + 32 + 32);
    prefixed.push(INTERNAL_PREFIX);
    prefixed.extend_from_slice(left);
    prefixed.extend_from_slice(right);
    hasher.hash(&prefixed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simple test hasher: XOR-fold to 32 bytes (deterministic, not cryptographic).
    /// Good enough for testing Merkle tree logic without external deps.
    struct TestHasher;

    impl Hasher for TestHasher {
        fn hash(&self, data: &[u8]) -> Hash256 {
            let mut result = [0u8; 32];
            for (i, &byte) in data.iter().enumerate() {
                result[i % 32] ^= byte;
            }
            // Add a simple mixing step for better distribution
            for i in 0..31 {
                result[i + 1] ^= result[i].wrapping_mul(31);
            }
            result
        }
    }

    #[test]
    fn test_merkle_root_deterministic() {
        let hasher = TestHasher;
        let leaves = vec![
            b"leaf0".to_vec(),
            b"leaf1".to_vec(),
            b"leaf2".to_vec(),
            b"leaf3".to_vec(),
        ];

        let root1 = merkle_root(&leaves, &hasher);
        let root2 = merkle_root(&leaves, &hasher);

        assert_eq!(root1, root2, "same leaves must produce same root");
    }

    #[test]
    fn test_merkle_root_changes_with_data() {
        let hasher = TestHasher;
        let leaves_a = vec![b"leaf0".to_vec(), b"leaf1".to_vec()];
        let leaves_b = vec![b"leaf0".to_vec(), b"DIFFERENT".to_vec()];

        let root_a = merkle_root(&leaves_a, &hasher);
        let root_b = merkle_root(&leaves_b, &hasher);

        assert_ne!(
            root_a, root_b,
            "different data must produce different roots"
        );
    }

    #[test]
    fn test_merkle_root_empty() {
        let hasher = TestHasher;
        let root = merkle_root(&[], &hasher);
        assert_eq!(root, [0u8; 32], "empty tree root should be all zeros");
    }

    #[test]
    fn test_merkle_root_single_leaf() {
        let hasher = TestHasher;
        let leaves = vec![b"only_leaf".to_vec()];
        let root = merkle_root(&leaves, &hasher);
        let expected = hash_leaf(b"only_leaf", &hasher);
        assert_eq!(root, expected, "single leaf root = leaf hash");
    }

    #[test]
    fn test_merkle_proof_valid() {
        let hasher = TestHasher;
        let leaves = vec![
            b"alpha".to_vec(),
            b"bravo".to_vec(),
            b"charlie".to_vec(),
            b"delta".to_vec(),
        ];

        // Generate and verify proof for each leaf
        for i in 0..leaves.len() {
            let proof = merkle_proof(&leaves, i, &hasher).expect("proof should exist");
            assert!(
                verify_merkle_proof(&leaves[i], &proof, &hasher),
                "proof for leaf {} should verify",
                i
            );
        }
    }

    #[test]
    fn test_merkle_proof_fails_on_tampered_leaf() {
        let hasher = TestHasher;
        let leaves = vec![
            b"alpha".to_vec(),
            b"bravo".to_vec(),
            b"charlie".to_vec(),
            b"delta".to_vec(),
        ];

        let proof = merkle_proof(&leaves, 1, &hasher).expect("proof should exist");

        // Verify with WRONG data should fail
        assert!(
            !verify_merkle_proof(b"TAMPERED", &proof, &hasher),
            "tampered leaf should fail verification"
        );
    }

    #[test]
    fn test_merkle_proof_odd_number_of_leaves() {
        let hasher = TestHasher;
        let leaves = vec![b"one".to_vec(), b"two".to_vec(), b"three".to_vec()];

        for i in 0..leaves.len() {
            let proof = merkle_proof(&leaves, i, &hasher).expect("proof should exist");
            assert!(
                verify_merkle_proof(&leaves[i], &proof, &hasher),
                "proof for leaf {} with odd tree should verify",
                i
            );
        }
    }

    #[test]
    fn test_merkle_proof_invalid_index() {
        let hasher = TestHasher;
        let leaves = vec![b"a".to_vec(), b"b".to_vec()];
        assert!(merkle_proof(&leaves, 5, &hasher).is_none());
        assert!(merkle_proof(&[], 0, &hasher).is_none());
    }

    #[test]
    fn test_merkle_tree_extend() {
        let hasher = TestHasher;
        let original = vec![b"a".to_vec(), b"b".to_vec()];
        let original_root = merkle_root(&original, &hasher);

        let new_root = extend_tree(&original, b"c".to_vec(), &hasher);

        assert_ne!(original_root, new_root, "extending should change root");

        // Verify the new root matches direct computation
        let all_leaves = vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
        let expected_root = merkle_root(&all_leaves, &hasher);
        assert_eq!(
            new_root, expected_root,
            "extend should match direct computation"
        );
    }

    #[test]
    fn test_domain_separation_leaf_vs_internal() {
        let hasher = TestHasher;
        // A leaf hash and an internal hash of the same data should differ
        let data = b"test_data";
        let leaf = hash_leaf(data, &hasher);

        let mut internal_input = Vec::new();
        internal_input.extend_from_slice(&[0u8; 32]);
        internal_input.extend_from_slice(&[0u8; 32]);
        let internal = hash_internal(&[0u8; 32], &[0u8; 32], &hasher);

        // They use different prefixes, so should be different
        assert_ne!(leaf, internal);
    }
}
