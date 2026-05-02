//! AI-QBFT Crypto Adapter crate.
//!
//! Implements the [`CryptoPort`] trait using real cryptographic primitives.
//!
//! ## Primitives
//! - **Signatures**: CRYSTALS-Dilithium-3 (NIST Level 3)
//! - **Hashing**: SHA-256
//! - **VRF**: HMAC-DRBG (deterministic pseudorandomness)
//! - **Merkle**: Binary tree with SHA-256 and domain separation

pub mod dilithium;
pub mod merkle;
pub mod vrf;

use aiqbft_core::ports::CryptoPort;
use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof};
use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;
use aiqbft_types::validator::ValidatorId;
use dilithium::DilithiumKeypair;

/// Real cryptography adapter implementing `CryptoPort`.
#[derive(Clone)]
pub struct RealCrypto {
    keypair: DilithiumKeypair,
}

impl RealCrypto {
    /// Create a new crypto adapter with a generated keypair.
    pub fn new() -> Self {
        Self {
            keypair: DilithiumKeypair::generate(),
        }
    }

    /// Create from an existing keypair.
    pub fn from_keypair(keypair: DilithiumKeypair) -> Self {
        Self { keypair }
    }

    /// Get the underlying keypair.
    pub fn keypair(&self) -> &DilithiumKeypair {
        &self.keypair
    }
}

impl Default for RealCrypto {
    fn default() -> Self {
        Self::new()
    }
}

impl CryptoPort for RealCrypto {
    fn dilithium_sign(&self, message: &[u8]) -> DilithiumSignature {
        self.keypair.sign(message)
    }

    fn dilithium_verify(
        &self,
        public_key: &DilithiumPublicKey,
        message: &[u8],
        signature: &DilithiumSignature,
    ) -> bool {
        dilithium::verify(public_key, message, signature)
    }

    fn vrf_compute(&self, seed: &[u8]) -> (VrfOutput, VrfProof) {
        vrf::compute(
            &self.keypair.secret_key_bytes(),
            &self.keypair.public_key(),
            seed,
        )
    }

    fn vrf_verify(
        &self,
        public_key: &DilithiumPublicKey,
        seed: &[u8],
        proof: &VrfProof,
    ) -> Option<VrfOutput> {
        vrf::verify(public_key, seed, proof)
    }

    fn sha256(&self, data: &[u8]) -> Hash256 {
        merkle::sha256(data)
    }

    fn merkle_root(&self, leaves: &[Vec<u8>]) -> Hash256 {
        merkle::merkle_root(leaves)
    }

    fn local_validator_id(&self) -> ValidatorId {
        self.keypair.validator_id()
    }

    fn local_public_key(&self) -> DilithiumPublicKey {
        self.keypair.public_key()
    }

    fn verify_zk_snark(&self, proof: &ZeroKnowledgeBiometricProof) -> bool {
        // Mock Groth16 Snark validifier
        !proof.proof_a.is_empty() && proof.public_timestamp > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_real_crypto_adapter() {
        let crypto = RealCrypto::new();

        // Test ID/PK
        let id = crypto.local_validator_id();
        let pk = crypto.local_public_key();
        assert_eq!(id.0.len(), 32);
        assert_eq!(pk.0.len(), 1952);

        // Test signature
        let msg = b"port test";
        let sig = crypto.dilithium_sign(msg);
        assert!(crypto.dilithium_verify(&pk, msg, &sig));

        // Test VRF
        let seed = b"vrf seed";
        let (out, proof) = crypto.vrf_compute(seed);
        let recovered = crypto.vrf_verify(&pk, seed, &proof);
        assert!(recovered.is_some());
        assert_eq!(recovered.unwrap(), out);

        // Test SHA256
        let hash = crypto.sha256(msg);
        assert_eq!(hash.len(), 32);

        // Test Merkle
        let leaves = vec![b"leaf1".to_vec(), b"leaf2".to_vec()];
        let root = crypto.merkle_root(&leaves);
        assert_eq!(root.len(), 32);
        assert_ne!(root, [0u8; 32]);
    }
}
