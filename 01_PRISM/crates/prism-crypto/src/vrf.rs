//! HMAC-SHA3-256 based VRF for PRISM.
//!
//! Used for:
//! - Committee selection in MPCV (verifier selection)
//! - VRF-based timestamps in CAPE (anti-backdating)
//!
//! Phase 2 uses HMAC-SHA3-256 for deterministic verifiable randomness.
//! Real ECVRF (RFC 9381) integration deferred to Phase 3.

use hmac::{Hmac, Mac};
use prism_types::crypto::{DilithiumPublicKey, VrfOutput, VrfProof};
use sha3::Sha3_256;

type HmacSha3 = Hmac<Sha3_256>;

/// Compute a VRF output and proof from a public key and seed.
///
/// Uses HMAC-SHA3-256(pk[..32], seed) for deterministic pseudorandomness.
/// The proof is the full 32-byte HMAC, the output is the first 8 bytes.
pub fn compute(pk: &DilithiumPublicKey, seed: &[u8]) -> (VrfOutput, VrfProof) {
    let mut key = [0u8; 32];
    let len = pk.0.len().min(32);
    key[..len].copy_from_slice(&pk.0[..len]);

    let mut mac = HmacSha3::new_from_slice(&key).expect("HMAC accepts any key size");
    mac.update(seed);
    let result = mac.finalize().into_bytes();

    let mut output = vec![0u8; 8];
    output.copy_from_slice(&result[..8]);

    let proof = result.to_vec();

    (VrfOutput(output), VrfProof(proof))
}

/// Verify a VRF proof and recover the output.
///
/// Returns `Some(VrfOutput)` if valid, `None` if invalid.
pub fn verify_vrf(
    pk: &DilithiumPublicKey,
    seed: &[u8],
    proof: &VrfProof,
) -> Option<VrfOutput> {
    if proof.0.len() != 32 {
        return None;
    }

    let mut key = [0u8; 32];
    let len = pk.0.len().min(32);
    key[..len].copy_from_slice(&pk.0[..len]);

    let mut mac = HmacSha3::new_from_slice(&key).expect("HMAC accepts any key size");
    mac.update(seed);

    if mac.verify_slice(&proof.0).is_err() {
        return None;
    }

    let mut output = vec![0u8; 8];
    output.copy_from_slice(&proof.0[..8]);
    Some(VrfOutput(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pk(id: u8) -> DilithiumPublicKey {
        DilithiumPublicKey(vec![id; 1952])
    }

    #[test]
    fn test_vrf_deterministic() {
        let pk = make_pk(1);
        let (out1, proof1) = compute(&pk, b"test_seed");
        let (out2, proof2) = compute(&pk, b"test_seed");
        assert_eq!(out1, out2);
        assert_eq!(proof1, proof2);
    }

    #[test]
    fn test_vrf_different_seeds() {
        let pk = make_pk(1);
        let (out1, _) = compute(&pk, b"seed1");
        let (out2, _) = compute(&pk, b"seed2");
        assert_ne!(out1, out2);
    }

    #[test]
    fn test_vrf_different_keys() {
        let pk1 = make_pk(1);
        let pk2 = make_pk(2);
        let (out1, _) = compute(&pk1, b"same_seed");
        let (out2, _) = compute(&pk2, b"same_seed");
        assert_ne!(out1, out2);
    }

    #[test]
    fn test_vrf_verify_valid() {
        let pk = make_pk(1);
        let (out, proof) = compute(&pk, b"valid_seed");
        let recovered = verify_vrf(&pk, b"valid_seed", &proof);
        assert!(recovered.is_some());
        assert_eq!(recovered.unwrap(), out);
    }

    #[test]
    fn test_vrf_verify_tampered_proof() {
        let pk = make_pk(1);
        let (_, mut proof) = compute(&pk, b"valid_seed");
        proof.0[0] ^= 0xFF;
        assert!(verify_vrf(&pk, b"valid_seed", &proof).is_none());
    }

    #[test]
    fn test_vrf_verify_wrong_key() {
        let pk1 = make_pk(1);
        let pk2 = make_pk(2);
        let (_, proof) = compute(&pk1, b"seed");
        assert!(verify_vrf(&pk2, b"seed", &proof).is_none());
    }

    #[test]
    fn test_vrf_verify_wrong_seed() {
        let pk = make_pk(1);
        let (_, proof) = compute(&pk, b"seed_a");
        assert!(verify_vrf(&pk, b"seed_b", &proof).is_none());
    }

    #[test]
    fn test_vrf_verify_bad_proof_length() {
        let pk = make_pk(1);
        let bad_proof = VrfProof(vec![0u8; 16]); // Wrong length
        assert!(verify_vrf(&pk, b"seed", &bad_proof).is_none());
    }
}
