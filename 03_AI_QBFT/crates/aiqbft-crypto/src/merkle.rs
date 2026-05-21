//! SHA-256 hashing and Merkle tree implementation for AI-QBFT.
//!
//! Used for:
//! - Block hash computation
//! - Reputation score commitment (VAIC `reputation_root`)
//! - Committee membership commitment (VAIC `committee_root`)
//!
//! The Merkle tree is a standard binary tree using SHA-256 as the hash function.
//! Leaf nodes are SHA-256(0x00 || leaf_data).
//! Internal nodes are SHA-256(0x01 || left || right).
//! This domain separation prevents second-preimage attacks.

use aiqbft_types::crypto::Hash256;
use sha2::{Digest, Sha256};

/// Compute SHA-256 hash of the given data.
///
/// # Arguments
///
/// * `data` - The bytes to hash.
///
/// # Returns
///
/// 32-byte SHA-256 digest.
pub fn sha256(data: &[u8]) -> Hash256 {
    let result = Sha256::digest(data);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}

/// Compute Merkle root over a list of leaf values.
///
/// Uses a standard binary Merkle tree with domain separation:
/// - Leaf hash: SHA-256(0x00 || leaf_data)
/// - Internal hash: SHA-256(0x01 || left || right)
///
/// If the number of leaves is odd, the last leaf is duplicated.
/// An empty list returns all zeros.
///
/// # Arguments
///
/// * `leaves` - Ordered list of leaf byte arrays.
///
/// # Returns
///
/// 32-byte Merkle root.
pub fn merkle_root(leaves: &[Vec<u8>]) -> Hash256 {
    if leaves.is_empty() {
        return [0u8; 32];
    }

    // Hash each leaf with domain separator 0x00.
    let mut current_level: Vec<Hash256> = leaves.iter().map(|leaf| hash_leaf(leaf)).collect();

    // Build tree bottom-up.
    while current_level.len() > 1 {
        let mut next_level = Vec::new();
        let mut i = 0;
        while i < current_level.len() {
            let left = current_level[i];
            // If odd number of nodes, duplicate the last one.
            let right = if i + 1 < current_level.len() {
                current_level[i + 1]
            } else {
                current_level[i]
            };
            next_level.push(hash_internal(&left, &right));
            i += 2;
        }
        current_level = next_level;
    }

    current_level[0]
}

/// Hash a leaf node with domain separator 0x00.
///
/// `H_leaf(data) = SHA-256(0x00 || data)`
fn hash_leaf(data: &[u8]) -> Hash256 {
    let mut hasher = Sha256::new();
    hasher.update([0x00]); // Domain separator for leaves
    hasher.update(data);
    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}

/// Hash an internal node with domain separator 0x01.
///
/// `H_internal(left, right) = SHA-256(0x01 || left || right)`
fn hash_internal(left: &Hash256, right: &Hash256) -> Hash256 {
    let mut hasher = Sha256::new();
    hasher.update([0x01]); // Domain separator for internal nodes
    hasher.update(left);
    hasher.update(right);
    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_known_vector() {
        // NIST test vector: SHA-256("abc") = ba7816bf...
        let hash = sha256(b"abc");
        assert_eq!(hash[0], 0xba);
        assert_eq!(hash[1], 0x78);
        assert_eq!(hash[2], 0x16);
        assert_eq!(hash[3], 0xbf);
    }

    #[test]
    fn test_sha256_empty() {
        // SHA-256("") = e3b0c442...
        let hash = sha256(b"");
        assert_eq!(hash[0], 0xe3);
        assert_eq!(hash[1], 0xb0);
    }

    #[test]
    fn test_merkle_root_single_leaf() {
        let leaves = vec![b"single leaf".to_vec()];
        let root = merkle_root(&leaves);
        // Single leaf: root = hash_leaf(data)
        let expected = hash_leaf(b"single leaf");
        assert_eq!(root, expected);
    }

    #[test]
    fn test_merkle_root_deterministic() {
        let leaves = vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
        let root1 = merkle_root(&leaves);
        let root2 = merkle_root(&leaves);
        assert_eq!(root1, root2);
    }

    #[test]
    fn test_merkle_root_order_dependent() {
        let leaves_ab = vec![b"a".to_vec(), b"b".to_vec()];
        let leaves_ba = vec![b"b".to_vec(), b"a".to_vec()];
        let root_ab = merkle_root(&leaves_ab);
        let root_ba = merkle_root(&leaves_ba);
        assert_ne!(
            root_ab, root_ba,
            "Different leaf order must produce different root"
        );
    }

    #[test]
    fn test_merkle_root_empty() {
        let root = merkle_root(&[]);
        assert_eq!(root, [0u8; 32]);
    }

    #[test]
    fn test_merkle_root_two_leaves() {
        let leaves = vec![b"left".to_vec(), b"right".to_vec()];
        let root = merkle_root(&leaves);
        let expected = hash_internal(&hash_leaf(b"left"), &hash_leaf(b"right"));
        assert_eq!(root, expected);
    }

    #[test]
    fn test_merkle_root_odd_leaves_duplicates_last() {
        // With 3 leaves, the third leaf is duplicated at level 1.
        let leaves = vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
        let root = merkle_root(&leaves);

        let h_a = hash_leaf(b"a");
        let h_b = hash_leaf(b"b");
        let h_c = hash_leaf(b"c");
        let left = hash_internal(&h_a, &h_b);
        let right = hash_internal(&h_c, &h_c); // Duplicated
        let expected = hash_internal(&left, &right);
        assert_eq!(root, expected);
    }
}
