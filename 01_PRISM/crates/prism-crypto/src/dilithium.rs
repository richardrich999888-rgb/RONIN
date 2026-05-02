//! Dilithium-3 (CRYSTALS-Dilithium, NIST Level 3) adapter for PRISM.
//!
//! Provides post-quantum digital signatures for content provenance certificates,
//! entity identity, and verifier attestations.
//!
//! ## Key Sizes (Dilithium-3, NIST Level 3)
//!
//! - Public key: 1952 bytes
//! - Secret key: 4000 bytes
//! - Signature: ~3293 bytes

use prism_types::crypto::{DilithiumPublicKey, DilithiumSignature};
use prism_types::identity::EntityId;
use pqcrypto_dilithium::dilithium3;
use pqcrypto_traits::sign::{DetachedSignature, PublicKey, SecretKey};
use sha3::{Digest, Sha3_256};

/// A Dilithium-3 keypair for signing and verification.
#[derive(Clone)]
pub struct DilithiumKeypair {
    pk: dilithium3::PublicKey,
    sk: dilithium3::SecretKey,
}

impl DilithiumKeypair {
    /// Generate a new Dilithium-3 keypair.
    pub fn generate() -> Self {
        let (pk, sk) = dilithium3::keypair();
        Self { pk, sk }
    }

    /// Sign a message with Dilithium-3.
    pub fn sign(&self, message: &[u8]) -> DilithiumSignature {
        let sig = dilithium3::detached_sign(message, &self.sk);
        DilithiumSignature(sig.as_bytes().to_vec())
    }

    /// Get the public key.
    pub fn public_key(&self) -> DilithiumPublicKey {
        DilithiumPublicKey(self.pk.as_bytes().to_vec())
    }

    /// Get the raw secret key bytes.
    pub fn secret_key_bytes(&self) -> Vec<u8> {
        self.sk.as_bytes().to_vec()
    }

    /// Derive an EntityId from this keypair's public key.
    ///
    /// EntityId = SHA3-256(public_key).
    pub fn entity_id(&self) -> EntityId {
        let hash = Sha3_256::digest(self.pk.as_bytes());
        EntityId::new(hash.to_vec())
    }

    /// Reconstruct a keypair from raw secret key bytes.
    pub fn from_secret_key(_sk_bytes: &[u8]) -> Result<Self, String> {
        // pqcrypto doesn't expose pk_from_sk. Callers should use from_parts.
        Err("Use from_parts(pk_bytes, sk_bytes) instead".to_string())
    }

    /// Reconstruct a keypair from raw public and secret key bytes.
    pub fn from_parts(pk_bytes: &[u8], sk_bytes: &[u8]) -> Result<Self, String> {
        let pk = dilithium3::PublicKey::from_bytes(pk_bytes)
            .map_err(|e| format!("Invalid public key: {e:?}"))?;
        let sk = dilithium3::SecretKey::from_bytes(sk_bytes)
            .map_err(|e| format!("Invalid secret key: {e:?}"))?;
        Ok(Self { pk, sk })
    }
}

/// Verify a Dilithium-3 signature.
pub fn verify(
    public_key: &DilithiumPublicKey,
    message: &[u8],
    signature: &DilithiumSignature,
) -> bool {
    let pk = match dilithium3::PublicKey::from_bytes(&public_key.0) {
        Ok(pk) => pk,
        Err(_) => return false,
    };
    let sig = match dilithium3::DetachedSignature::from_bytes(&signature.0) {
        Ok(sig) => sig,
        Err(_) => return false,
    };

    dilithium3::verify_detached_signature(&sig, message, &pk).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign_verify_round_trip() {
        let kp = DilithiumKeypair::generate();
        let msg = b"PRISM content provenance certificate";
        let sig = kp.sign(msg);
        let pk = kp.public_key();
        assert!(verify(&pk, msg, &sig));
    }

    #[test]
    fn test_wrong_key_fails() {
        let kp1 = DilithiumKeypair::generate();
        let kp2 = DilithiumKeypair::generate();
        let msg = b"signed by kp1";
        let sig = kp1.sign(msg);
        assert!(!verify(&kp2.public_key(), msg, &sig));
    }

    #[test]
    fn test_tampered_message_fails() {
        let kp = DilithiumKeypair::generate();
        let sig = kp.sign(b"original");
        assert!(!verify(&kp.public_key(), b"tampered", &sig));
    }

    #[test]
    fn test_entity_id_from_pk() {
        let kp = DilithiumKeypair::generate();
        let eid = kp.entity_id();
        assert_eq!(eid.as_bytes().len(), 32); // SHA3-256 output
    }

    #[test]
    fn test_public_key_size() {
        let kp = DilithiumKeypair::generate();
        assert_eq!(kp.public_key().0.len(), 1952);
    }

    #[test]
    fn test_invalid_pk_bytes() {
        let kp = DilithiumKeypair::generate();
        let sig = kp.sign(b"test");
        let bad_pk = DilithiumPublicKey(vec![0xFF; 100]);
        assert!(!verify(&bad_pk, b"test", &sig));
    }

    #[test]
    fn test_invalid_sig_bytes() {
        let kp = DilithiumKeypair::generate();
        let bad_sig = DilithiumSignature(vec![0xFF; 100]);
        assert!(!verify(&kp.public_key(), b"test", &bad_sig));
    }

    #[test]
    fn test_from_parts_round_trip() {
        let kp = DilithiumKeypair::generate();
        let pk_bytes = kp.public_key().0.clone();
        let sk_bytes = kp.secret_key_bytes();

        let kp2 = DilithiumKeypair::from_parts(&pk_bytes, &sk_bytes).unwrap();

        let msg = b"round trip test";
        let sig = kp2.sign(msg);
        assert!(verify(&kp.public_key(), msg, &sig));
    }
}
