//! Deterministic HMAC-DRBG based VRF implementation.
//!
//! For Phase 2, we derive the VRF output from HMAC-SHA256(secret_key, seed)
//! and prove correctness by signing `(seed || output)` with Dilithium-3.
//!
//! In production, this is replaced by ECVRF (RFC 9381).

use aiqbft_types::crypto::{DilithiumPublicKey, VrfOutput, VrfProof};
use hmac::{Hmac, Mac};
use pqcrypto_dilithium::dilithium3;
use pqcrypto_traits::sign::{DetachedSignature, PublicKey, SecretKey};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;
const OUTPUT_LEN: usize = 8;
const DOMAIN_TAG: &[u8] = b"AIQBFT_VRF_V1";

/// Compute a VRF output and proof deterministically from a key and seed.
///
/// Output: first 8 bytes of `HMAC-SHA256(sk, DOMAIN_TAG || seed)`.
/// Proof: `output || DilithiumSign(seed || output)`.
///
/// # Arguments
///
/// * `sk` - Secret key bytes (Dilithium-3 secret key).
/// * `_pk` - Public key bytes (unused in compute path).
/// * `seed` - The input seed to sign
pub fn compute(sk: &[u8], _pk: &DilithiumPublicKey, seed: &[u8]) -> (VrfOutput, VrfProof) {
    let mut mac = HmacSha256::new_from_slice(sk).expect("HMAC can take key of any size");
    mac.update(DOMAIN_TAG);
    mac.update(seed);
    let result = mac.finalize().into_bytes();

    // Output is the first 8 bytes (sufficient for leader election weights).
    let mut output = vec![0u8; OUTPUT_LEN];
    output.copy_from_slice(&result[..OUTPUT_LEN]);

    // Proof binds output to seed under the secret key.
    let message = proof_message(seed, &output);
    let sk_obj = dilithium3::SecretKey::from_bytes(sk)
        .expect("compute() requires valid Dilithium-3 secret key bytes");
    let sig = dilithium3::detached_sign(&message, &sk_obj);

    let mut proof = output.clone();
    proof.extend_from_slice(sig.as_bytes());

    (VrfOutput(output), VrfProof(proof))
}

/// Verify a VRF proof and recover the output.
///
/// # Arguments
///
/// * `pk` - The signer's public key.
/// * `seed` - The input seed.
/// * `proof` - The VRF proof to verify.
///
/// # Returns
///
/// `Some(VrfOutput)` if valid, `None` if invalid.
pub fn verify(pk: &DilithiumPublicKey, seed: &[u8], proof: &VrfProof) -> Option<VrfOutput> {
    if proof.0.len() <= OUTPUT_LEN {
        return None;
    }

    let output = proof.0[..OUTPUT_LEN].to_vec();
    let sig_bytes = &proof.0[OUTPUT_LEN..];
    let pk_obj = dilithium3::PublicKey::from_bytes(&pk.0).ok()?;
    let sig_obj = dilithium3::DetachedSignature::from_bytes(sig_bytes).ok()?;

    let message = proof_message(seed, &output);
    if dilithium3::verify_detached_signature(&sig_obj, &message, &pk_obj).is_err() {
        return None;
    }

    Some(VrfOutput(output))
}

fn proof_message(seed: &[u8], output: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(DOMAIN_TAG.len() + 4 + seed.len() + output.len());
    msg.extend_from_slice(DOMAIN_TAG);
    msg.extend_from_slice(&(seed.len() as u32).to_be_bytes());
    msg.extend_from_slice(seed);
    msg.extend_from_slice(output);
    msg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dilithium::DilithiumKeypair;

    fn make_keypair() -> DilithiumKeypair {
        DilithiumKeypair::generate()
    }

    #[test]
    fn test_vrf_deterministic() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let sk = kp.secret_key_bytes();
        let seed = b"test_seed";
        let (out1, proof1) = compute(&sk, &pk, seed);
        let (out2, proof2) = compute(&sk, &pk, seed);
        assert_eq!(out1, out2);
        assert!(verify(&pk, seed, &proof1).is_some());
        assert!(verify(&pk, seed, &proof2).is_some());
    }

    #[test]
    fn test_vrf_different_seeds_different_outputs() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let sk = kp.secret_key_bytes();
        let (out1, _) = compute(&sk, &pk, b"seed1");
        let (out2, _) = compute(&sk, &pk, b"seed2");
        assert_ne!(out1, out2);
    }

    #[test]
    fn test_vrf_different_keys_different_outputs() {
        let kp1 = make_keypair();
        let kp2 = make_keypair();
        let pk1 = kp1.public_key();
        let pk2 = kp2.public_key();
        let seed = b"test_seed";
        let (out1, _) = compute(&kp1.secret_key_bytes(), &pk1, seed);
        let (out2, _) = compute(&kp2.secret_key_bytes(), &pk2, seed);
        assert_ne!(out1, out2);
    }

    #[test]
    fn test_vrf_verify_valid_proof() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let seed = b"valid_seed";
        let (out, proof) = compute(&kp.secret_key_bytes(), &pk, seed);

        let recovered = verify(&pk, seed, &proof);
        assert!(recovered.is_some());
        assert_eq!(recovered.unwrap(), out);
    }

    #[test]
    fn test_vrf_verify_invalid_proof() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let seed = b"valid_seed";
        let (_, mut proof) = compute(&kp.secret_key_bytes(), &pk, seed);

        // Tamper with the signature bytes in the proof.
        let last = proof.0.len() - 1;
        proof.0[last] ^= 0xFF;

        let recovered = verify(&pk, seed, &proof);
        assert!(recovered.is_none());
    }

    #[test]
    fn test_vrf_verify_wrong_key() {
        let kp1 = make_keypair();
        let kp2 = make_keypair();
        let pk1 = kp1.public_key();
        let pk2 = kp2.public_key();
        let seed = b"valid_seed";
        let (_, proof) = compute(&kp1.secret_key_bytes(), &pk1, seed);

        // Verify with pk2 should fail
        let recovered = verify(&pk2, seed, &proof);
        assert!(recovered.is_none());
    }

    #[test]
    fn test_vrf_verify_tampered_output_bytes() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let seed = b"valid_seed";
        let (_, mut proof) = compute(&kp.secret_key_bytes(), &pk, seed);

        // Tamper with the output bytes embedded at the start of the proof.
        proof.0[0] ^= 0xA5;

        let recovered = verify(&pk, seed, &proof);
        assert!(recovered.is_none());
    }

    #[test]
    fn test_vrf_verify_rejects_output_only_proof() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let seed = b"valid_seed";
        let (out, _) = compute(&kp.secret_key_bytes(), &pk, seed);

        // Proof must include signature bytes; output-only is invalid.
        let output_only_proof = VrfProof(out.0);
        let recovered = verify(&pk, seed, &output_only_proof);
        assert!(recovered.is_none());
    }

    #[test]
    fn test_vrf_verify_wrong_seed_fails() {
        let kp = make_keypair();
        let pk = kp.public_key();
        let (_, proof) = compute(&kp.secret_key_bytes(), &pk, b"seed_a");

        let recovered = verify(&pk, b"seed_b", &proof);
        assert!(recovered.is_none());
    }
}
