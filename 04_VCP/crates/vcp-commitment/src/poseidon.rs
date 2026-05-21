//! Poseidon hash function trait and stub implementation.
//!
//! Poseidon is an algebraic hash function designed for efficient ZK circuit
//! evaluation. VCP uses it for commitments that will be verified inside
//! zero-knowledge proofs (Level 5: FormallyProven).
//!
//! ## Stub Implementation
//!
//! The default implementation uses SHA-256 truncation as a placeholder.
//! This is **NOT** a valid Poseidon hash and MUST be replaced for production
//! ZK integration.
//!
//! ## Production Implementation Path
//!
//! For production, implement `PoseidonHasher` over:
//! - BN254 scalar field (for Groth16/PLONK on Ethereum)
//! - Goldilocks field (for Plonky2/STARKs)
//!
//! Recommended libraries:
//! - `neptune` (Rust, BN254 Poseidon)
//! - `plonky2` (Goldilocks Poseidon)

use sha2::{Digest, Sha256};

/// Trait for Poseidon hash computation.
///
/// Abstracts over field-specific Poseidon implementations.
/// The hash output is a 32-byte array (field element serialized to bytes).
pub trait PoseidonHasher: Send + Sync {
    /// Hashes a sequence of field elements (represented as byte chunks).
    ///
    /// Each element in `inputs` is a serialized field element.
    /// The output is a single field element hash, serialized as 32 bytes.
    fn hash(&self, inputs: &[&[u8]]) -> [u8; 32];

    /// Hashes two 32-byte values (for Merkle tree internal nodes).
    ///
    /// This is the most performance-critical operation, called O(n) times
    /// for a Merkle tree with n leaves.
    fn hash_pair(&self, left: &[u8; 32], right: &[u8; 32]) -> [u8; 32];

    /// Returns the name of this Poseidon implementation for logging.
    fn implementation_name(&self) -> &'static str;
}

/// Stub Poseidon implementation using SHA-256 truncation.
///
/// **WARNING**: This is NOT a valid Poseidon hash. It provides the correct
/// interface and deterministic behavior for testing, but does NOT have
/// the algebraic properties required for ZK proof verification.
///
/// The stub is gated behind `#[cfg(not(feature = "production-poseidon"))]`
/// and will be replaced by a real implementation when the feature is enabled.
#[cfg(not(feature = "production-poseidon"))]
pub struct StubPoseidonHasher;

#[cfg(not(feature = "production-poseidon"))]
impl Default for StubPoseidonHasher {
    fn default() -> Self {
        Self
    }
}

#[cfg(not(feature = "production-poseidon"))]
impl StubPoseidonHasher {
    /// Creates a new stub Poseidon hasher.
    pub fn new() -> Self {
        Self
    }
}

#[cfg(not(feature = "production-poseidon"))]
impl PoseidonHasher for StubPoseidonHasher {
    fn hash(&self, inputs: &[&[u8]]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        // Domain separation for stub implementation
        hasher.update(b"VCP-STUB-POSEIDON/");
        for input in inputs {
            hasher.update((input.len() as u32).to_le_bytes());
            hasher.update(input);
        }
        let result = hasher.finalize();
        let mut output = [0u8; 32];
        output.copy_from_slice(&result);
        output
    }

    fn hash_pair(&self, left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
        let mut hasher = Sha256::new();
        hasher.update(b"VCP-STUB-POSEIDON-PAIR/");
        hasher.update(left);
        hasher.update(right);
        let result = hasher.finalize();
        let mut output = [0u8; 32];
        output.copy_from_slice(&result);
        output
    }

    fn implementation_name(&self) -> &'static str {
        "StubPoseidon(SHA-256)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "production-poseidon"))]
    fn make_hasher() -> StubPoseidonHasher {
        StubPoseidonHasher::new()
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_deterministic() {
        let hasher = make_hasher();
        let inputs: &[&[u8]] = &[b"hello", b"world"];
        let h1 = hasher.hash(inputs);
        let h2 = hasher.hash(inputs);
        assert_eq!(h1, h2);
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_different_inputs() {
        let hasher = make_hasher();
        let h1 = hasher.hash(&[b"a"]);
        let h2 = hasher.hash(&[b"b"]);
        assert_ne!(h1, h2);
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_pair_deterministic() {
        let hasher = make_hasher();
        let left = [1u8; 32];
        let right = [2u8; 32];
        let h1 = hasher.hash_pair(&left, &right);
        let h2 = hasher.hash_pair(&left, &right);
        assert_eq!(h1, h2);
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_pair_order_matters() {
        let hasher = make_hasher();
        let a = [1u8; 32];
        let b = [2u8; 32];
        let h_ab = hasher.hash_pair(&a, &b);
        let h_ba = hasher.hash_pair(&b, &a);
        assert_ne!(h_ab, h_ba, "hash_pair must be order-dependent");
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_empty_input() {
        let hasher = make_hasher();
        let h = hasher.hash(&[]);
        assert_ne!(h, [0u8; 32]);
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_implementation_name() {
        let hasher = make_hasher();
        assert_eq!(hasher.implementation_name(), "StubPoseidon(SHA-256)");
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn stub_hash_input_count_matters() {
        let hasher = make_hasher();
        // ["ab"] vs ["a", "b"] should differ (length-prefixed)
        let h1 = hasher.hash(&[b"ab"]);
        let h2 = hasher.hash(&[b"a", b"b"]);
        assert_ne!(h1, h2);
    }
}
