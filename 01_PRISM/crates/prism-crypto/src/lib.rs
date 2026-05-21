//! PRISM Crypto Adapter crate.
//!
//! Implements the cryptographic port traits from `prism-core::ports` using real primitives:
//!
//! - **Signatures**: CRYSTALS-Dilithium-3 (NIST Level 3, ML-DSA-65)
//! - **Hashing**: SHA3-256 (Keccak sponge construction)
//! - **VRF**: HMAC-SHA3-256 (deterministic pseudorandomness)
//! - **Key Generation**: Dilithium-3 keypair generation

pub mod dilithium;
pub mod hasher;
pub mod vrf;

use prism_core::ports::{Hasher, KeyGenerator, Signer, SignatureVerifier, VrfPort};
use prism_types::crypto::{
    DilithiumPublicKey, DilithiumSignature, Hash256, VrfOutput, VrfProof,
};

use dilithium::DilithiumKeypair;

/// Real cryptography adapter implementing all PRISM crypto port traits.
///
/// Holds a Dilithium-3 keypair for signing operations.
/// Verification, hashing, and VRF are stateless but require the struct
/// to satisfy the trait interface.
#[derive(Clone)]
pub struct PrismCrypto {
    keypair: DilithiumKeypair,
}

impl PrismCrypto {
    /// Create a new crypto adapter with a freshly generated keypair.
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

    /// Get this entity's public key.
    pub fn public_key(&self) -> DilithiumPublicKey {
        self.keypair.public_key()
    }

    /// Get this entity's ID (SHA3-256 of public key).
    pub fn entity_id(&self) -> prism_types::identity::EntityId {
        self.keypair.entity_id()
    }
}

impl Default for PrismCrypto {
    fn default() -> Self {
        Self::new()
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Port Trait Implementations
// ═══════════════════════════════════════════════════════════════════════════

impl Signer for PrismCrypto {
    fn sign(&self, message: &[u8]) -> Result<DilithiumSignature, String> {
        Ok(self.keypair.sign(message))
    }
}

impl SignatureVerifier for PrismCrypto {
    fn verify(
        &self,
        pk: &DilithiumPublicKey,
        message: &[u8],
        signature: &DilithiumSignature,
    ) -> Result<bool, String> {
        Ok(dilithium::verify(pk, message, signature))
    }
}

impl Hasher for PrismCrypto {
    fn hash(&self, data: &[u8]) -> Hash256 {
        hasher::sha3_256(data)
    }
}

impl KeyGenerator for PrismCrypto {
    /// Returns this instance's own keypair.
    ///
    /// Each `PrismCrypto` instance represents a single entity's cryptographic identity.
    /// To create a new entity, instantiate a new `PrismCrypto::new()` first.
    fn generate_dilithium_keypair(&self) -> Result<(DilithiumPublicKey, Vec<u8>), String> {
        Ok((self.keypair.public_key(), self.keypair.secret_key_bytes()))
    }
}

impl VrfPort for PrismCrypto {
    fn compute(&self, seed: &[u8]) -> Result<(VrfOutput, VrfProof), String> {
        Ok(vrf::compute(&self.keypair.public_key(), seed))
    }

    fn verify(
        &self,
        pk: &DilithiumPublicKey,
        seed: &[u8],
        proof: &VrfProof,
    ) -> Result<Option<VrfOutput>, String> {
        Ok(vrf::verify_vrf(pk, seed, proof))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signer_port() {
        let crypto = PrismCrypto::new();
        let msg = b"PRISM port test";
        let sig = crypto.sign(msg).unwrap();
        let pk = crypto.public_key();
        let valid = <PrismCrypto as SignatureVerifier>::verify(&crypto, &pk, msg, &sig).unwrap();
        assert!(valid);
    }

    #[test]
    fn test_hasher_port() {
        let crypto = PrismCrypto::new();
        let hash = <PrismCrypto as Hasher>::hash(&crypto, b"test data");
        assert_eq!(hash.len(), 32);
        assert_ne!(hash, [0u8; 32]);
    }

    #[test]
    fn test_hasher_deterministic() {
        let crypto = PrismCrypto::new();
        let h1 = <PrismCrypto as Hasher>::hash(&crypto, b"same input");
        let h2 = <PrismCrypto as Hasher>::hash(&crypto, b"same input");
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_key_generator_port() {
        let crypto = PrismCrypto::new();
        let (pk, sk_bytes) = crypto.generate_dilithium_keypair().unwrap();
        assert_eq!(pk.0.len(), 1952);  // Dilithium-3 PK size
        assert_eq!(sk_bytes.len(), 4032); // Dilithium-3 SK size
    }

    #[test]
    fn test_vrf_port() {
        let crypto = PrismCrypto::new();
        let pk = crypto.public_key();
        let seed = b"committee selection seed";

        let (out, proof) = <PrismCrypto as VrfPort>::compute(&crypto, seed).unwrap();
        let recovered = <PrismCrypto as VrfPort>::verify(&crypto, &pk, seed, &proof).unwrap();

        assert!(recovered.is_some());
        assert_eq!(recovered.unwrap(), out);
    }

    #[test]
    fn test_entity_id_is_32_bytes() {
        let crypto = PrismCrypto::new();
        let eid = crypto.entity_id();
        assert_eq!(eid.as_bytes().len(), 32);
    }

    #[test]
    fn test_sign_verify_different_keys() {
        let crypto1 = PrismCrypto::new();
        let crypto2 = PrismCrypto::new();
        let msg = b"cross-key test";
        let sig = crypto1.sign(msg).unwrap();
        let valid = <PrismCrypto as SignatureVerifier>::verify(
            &crypto2,
            &crypto1.public_key(),
            msg,
            &sig,
        )
        .unwrap();
        assert!(valid, "Verify with correct PK should succeed");

        let invalid = <PrismCrypto as SignatureVerifier>::verify(
            &crypto2,
            &crypto2.public_key(),
            msg,
            &sig,
        )
        .unwrap();
        assert!(!invalid, "Verify with wrong PK should fail");
    }

    #[test]
    fn test_generated_key_can_sign_and_verify() {
        let crypto = PrismCrypto::new();
        let (new_pk, new_sk) = crypto.generate_dilithium_keypair().unwrap();

        // Build a new crypto adapter from the generated keypair
        let kp = DilithiumKeypair::from_parts(&new_pk.0, &new_sk).unwrap();
        let new_crypto = PrismCrypto::from_keypair(kp);

        let msg = b"generated key message";
        let sig = new_crypto.sign(msg).unwrap();
        let valid =
            <PrismCrypto as SignatureVerifier>::verify(&crypto, &new_pk, msg, &sig).unwrap();
        assert!(valid);
    }
}
