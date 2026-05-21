//! Dilithium-3 (CRYSTALS-Dilithium, NIST Level 3) adapter.
//!
//! Provides post-quantum digital signatures using the `pqcrypto-dilithium` crate.
//! All consensus messages MUST be signed with Dilithium-3 (RULE 2).
//!
//! ## Key Sizes (Dilithium-3, NIST Level 3)
//!
//! - Public key: 1952 bytes
//! - Secret key: 4000 bytes
//! - Signature: ~3293 bytes

use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature};
use aiqbft_types::validator::ValidatorId;
use pqcrypto_dilithium::dilithium3;
use pqcrypto_traits::sign::{DetachedSignature, PublicKey, SecretKey};

/// A Dilithium-3 keypair for signing and verification.
#[derive(Clone)]
pub struct DilithiumKeypair {
    /// The public key (1952 bytes).
    pk: dilithium3::PublicKey,
    /// The secret key (4000 bytes).
    sk: dilithium3::SecretKey,
}

impl DilithiumKeypair {
    /// Generate a new Dilithium-3 keypair.
    ///
    /// Uses the pqcrypto library's internal CSPRNG.
    /// In production, key material should be generated inside an HSM.
    pub fn generate() -> Self {
        let (pk, sk) = dilithium3::keypair();
        Self { pk, sk }
    }

    /// Sign a message with Dilithium-3.
    ///
    /// # Arguments
    ///
    /// * `message` - The bytes to sign.
    ///
    /// # Returns
    ///
    /// A `DilithiumSignature` wrapping the raw signature bytes.
    pub fn sign(&self, message: &[u8]) -> DilithiumSignature {
        let sig = dilithium3::detached_sign(message, &self.sk);
        DilithiumSignature(sig.as_bytes().to_vec())
    }

    /// Get the public key as the types crate's `DilithiumPublicKey`.
    pub fn public_key(&self) -> DilithiumPublicKey {
        DilithiumPublicKey(self.pk.as_bytes().to_vec())
    }

    /// Export raw secret key bytes.
    ///
    /// Used by the local VRF construction in Phase 2.
    pub fn secret_key_bytes(&self) -> Vec<u8> {
        self.sk.as_bytes().to_vec()
    }

    /// Derive a `ValidatorId` from this keypair's public key.
    ///
    /// The validator ID is the first 32 bytes of SHA-256(public_key).
    pub fn validator_id(&self) -> ValidatorId {
        use sha2::{Digest, Sha256};
        let hash = Sha256::digest(self.pk.as_bytes());
        ValidatorId(hash[..32].to_vec())
    }
}

/// Verify a Dilithium-3 signature.
///
/// # Arguments
///
/// * `public_key` - The signer's public key.
/// * `message` - The message that was signed.
/// * `signature` - The signature to verify.
///
/// # Returns
///
/// `true` if the signature is valid, `false` otherwise.
pub fn verify(
    public_key: &DilithiumPublicKey,
    message: &[u8],
    signature: &DilithiumSignature,
) -> bool {
    // Reconstruct the pqcrypto types from raw bytes.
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
    fn test_dilithium_sign_verify_round_trip() {
        let kp = DilithiumKeypair::generate();
        let msg = b"AI-QBFT consensus message";
        let sig = kp.sign(msg);
        let pk = kp.public_key();
        assert!(verify(&pk, msg, &sig));
    }

    #[test]
    fn test_dilithium_wrong_key_fails() {
        let kp1 = DilithiumKeypair::generate();
        let kp2 = DilithiumKeypair::generate();
        let msg = b"signed by kp1";
        let sig = kp1.sign(msg);
        let pk2 = kp2.public_key();
        // Verify with wrong key must fail.
        assert!(!verify(&pk2, msg, &sig));
    }

    #[test]
    fn test_dilithium_tampered_message_fails() {
        let kp = DilithiumKeypair::generate();
        let msg = b"original message";
        let sig = kp.sign(msg);
        let pk = kp.public_key();
        let tampered = b"tampered message";
        assert!(!verify(&pk, tampered, &sig));
    }

    #[test]
    fn test_validator_id_derived_from_pk() {
        let kp = DilithiumKeypair::generate();
        let vid = kp.validator_id();
        // ValidatorId should be 32 bytes (SHA-256 output).
        assert_eq!(vid.0.len(), 32);
    }

    #[test]
    fn test_public_key_size() {
        let kp = DilithiumKeypair::generate();
        let pk = kp.public_key();
        // Dilithium-3 public key is 1952 bytes.
        assert_eq!(pk.0.len(), 1952);
    }

    #[test]
    fn test_invalid_pk_bytes_returns_false() {
        let kp = DilithiumKeypair::generate();
        let msg = b"test";
        let sig = kp.sign(msg);
        let bad_pk = DilithiumPublicKey(vec![0xFF; 100]); // Wrong size
        assert!(!verify(&bad_pk, msg, &sig));
    }

    #[test]
    fn test_invalid_sig_bytes_returns_false() {
        let kp = DilithiumKeypair::generate();
        let pk = kp.public_key();
        let bad_sig = DilithiumSignature(vec![0xFF; 100]); // Wrong size
        assert!(!verify(&pk, b"test", &bad_sig));
    }
}
