//! SHA3-256 hashing adapter for PRISM.
//!
//! PRISM uses SHA3-256 (Keccak) throughout — distinct from AI-QBFT's SHA-256.
//! This is a deliberate design choice: SHA3 is a different algorithm family
//! (sponge construction vs Merkle-Damgard), providing cryptographic diversity.

use prism_types::crypto::Hash256;
use sha3::{Digest, Sha3_256};

/// Compute SHA3-256 hash of the given data.
pub fn sha3_256(data: &[u8]) -> Hash256 {
    let result = Sha3_256::digest(data);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha3_empty() {
        // SHA3-256("") = a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a
        let hash = sha3_256(b"");
        assert_eq!(hash[0], 0xa7);
        assert_eq!(hash[1], 0xff);
        assert_eq!(hash[2], 0xc6);
        assert_eq!(hash[3], 0xf8);
    }

    #[test]
    fn test_sha3_abc() {
        // SHA3-256("abc") = 3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532
        let hash = sha3_256(b"abc");
        assert_eq!(hash[0], 0x3a);
        assert_eq!(hash[1], 0x98);
        assert_eq!(hash[2], 0x5d);
        assert_eq!(hash[3], 0xa7);
    }

    #[test]
    fn test_sha3_deterministic() {
        let h1 = sha3_256(b"content provenance");
        let h2 = sha3_256(b"content provenance");
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_sha3_different_inputs() {
        let h1 = sha3_256(b"input_a");
        let h2 = sha3_256(b"input_b");
        assert_ne!(h1, h2);
    }
}
