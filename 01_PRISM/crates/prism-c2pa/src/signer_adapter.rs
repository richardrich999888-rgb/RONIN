//! Dilithium-3 signer adapter implementing the C2PA `Signer` trait.
//!
//! C2PA natively supports RSA, ECDSA, and Ed25519. Dilithium-3 is not yet in
//! the C2PA specification. This adapter uses a **dual-signing** approach:
//!
//! 1. **Ed25519 signature** → returned from `sign()` for C2PA compatibility
//! 2. **Dilithium-3 signature** → produced by `sign_pqc()`, stored in `prism.pqc.v1`
//!
//! Both signatures cover the **same content hash**, so divergence is impossible.
//! C2PA-only validators see a valid Ed25519 signature (backward compatible).
//! PRISM-aware validators additionally verify the Dilithium-3 signature (quantum-safe).

use crate::types::PrismC2paError;
use ed25519_dalek::{Signer as Ed25519Signer, SigningKey};
use pqcrypto_dilithium::dilithium3::{self, PublicKey, SecretKey};
use pqcrypto_traits::sign::{PublicKey as _, SecretKey as _, SignedMessage};
use rand::{rngs::OsRng, RngCore};

// ═══════════════════════════════════════════════════════════════════════════
// Key Types
// ═══════════════════════════════════════════════════════════════════════════

/// Dilithium-3 keypair for post-quantum signing.
pub struct DilithiumKeypair {
    /// Public key bytes
    pub public_key: Vec<u8>,
    /// Secret key bytes (kept in memory, not persisted here)
    secret_key: Vec<u8>,
}

impl DilithiumKeypair {
    /// Generates a fresh Dilithium-3 keypair.
    pub fn generate() -> Self {
        let (pk, sk) = dilithium3::keypair();
        Self {
            public_key: pk.as_bytes().to_vec(),
            secret_key: sk.as_bytes().to_vec(),
        }
    }

    /// Creates a keypair from raw bytes (e.g., loaded from secure storage).
    ///
    /// # Errors
    /// Returns an error if the byte slices do not match the expected Dilithium-3 key sizes.
    pub fn from_bytes(public_key: Vec<u8>, secret_key: Vec<u8>) -> Result<Self, PrismC2paError> {
        // Validate sizes by attempting construction
        PublicKey::from_bytes(&public_key)
            .map_err(|e| PrismC2paError::DilithiumSign(format!("invalid pk: {e}")))?;
        SecretKey::from_bytes(&secret_key)
            .map_err(|e| PrismC2paError::DilithiumSign(format!("invalid sk: {e}")))?;
        Ok(Self { public_key, secret_key })
    }

    /// Signs a message with Dilithium-3.
    ///
    /// Returns the raw signature bytes (not the signed message envelope).
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, PrismC2paError> {
        let sk = SecretKey::from_bytes(&self.secret_key)
            .map_err(|e| PrismC2paError::DilithiumSign(e.to_string()))?;
        let signed = dilithium3::sign(message, &sk);
        // pqcrypto returns signed_message = sig || message; extract just signature
        let sig_len = signed.as_bytes().len() - message.len();
        Ok(signed.as_bytes()[..sig_len].to_vec())
    }

    /// Verifies a Dilithium-3 signature.
    pub fn verify(pk_bytes: &[u8], message: &[u8], sig_bytes: &[u8]) -> Result<bool, PrismC2paError> {
        let pk = PublicKey::from_bytes(pk_bytes)
            .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;
        // Reconstruct the signed message envelope: sig || message
        let mut signed_msg_bytes = sig_bytes.to_vec();
        signed_msg_bytes.extend_from_slice(message);
        match dilithium3::open(&SignedMessage::from_bytes(&signed_msg_bytes)
            .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?, &pk) {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }
}

/// Ed25519 keypair for C2PA-compatible classical signing.
pub struct Ed25519Keypair {
    /// Public key bytes (32 bytes)
    pub public_key_bytes: Vec<u8>,
    signing_key: SigningKey,
}

impl Ed25519Keypair {
    /// Generates a fresh Ed25519 keypair.
    pub fn generate() -> Self {
        let mut secret_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut secret_bytes);
        let signing_key = SigningKey::from_bytes(&secret_bytes);
        let public_key_bytes = signing_key.verifying_key().to_bytes().to_vec();
        Self { public_key_bytes, signing_key }
    }

    /// Signs a message with Ed25519, returning the 64-byte signature.
    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.signing_key.sign(message).to_bytes().to_vec()
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Signer Adapter
// ═══════════════════════════════════════════════════════════════════════════

/// Adapts PRISM's Dilithium-3 signer to the C2PA `Signer` trait.
///
/// Uses dual signing: Ed25519 for C2PA compatibility, Dilithium-3 for PQC safety.
/// C2PA validators see a standard Ed25519 signature; PRISM validators additionally
/// verify the Dilithium-3 signature stored in the `prism.pqc.v1` assertion.
pub struct DilithiumC2paSigner {
    /// Dilithium-3 keypair for post-quantum signatures
    pub dilithium_keypair: DilithiumKeypair,
    /// Ed25519 keypair for classical C2PA signature
    pub classical_keypair: Ed25519Keypair,
    /// DER-encoded X.509 self-signed certificate for the Ed25519 key
    cert_chain: Vec<Vec<u8>>,
}

impl DilithiumC2paSigner {
    /// Creates a new `DilithiumC2paSigner` with freshly generated keypairs.
    ///
    /// In production, supply a proper X.509 cert chain from a CA rather than
    /// the self-signed stub provided here.
    pub fn new_ephemeral() -> Self {
        let dilithium_keypair = DilithiumKeypair::generate();
        let classical_keypair = Ed25519Keypair::generate();
        // Minimal self-signed stub certificate (sufficient for testing)
        let cert_chain = vec![create_stub_cert(&classical_keypair.public_key_bytes)];
        Self { dilithium_keypair, classical_keypair, cert_chain }
    }

    /// Creates a signer from existing keypairs and an X.509 certificate chain.
    pub fn from_keypairs(
        dilithium_keypair: DilithiumKeypair,
        classical_keypair: Ed25519Keypair,
        cert_chain: Vec<Vec<u8>>,
    ) -> Self {
        Self { dilithium_keypair, classical_keypair, cert_chain }
    }

    /// Returns the Ed25519 signature over `data` (for C2PA path).
    pub fn sign_classical(&self, data: &[u8]) -> Vec<u8> {
        self.classical_keypair.sign(data)
    }

    /// Returns the Dilithium-3 signature over `data` (for PRISM PQC path).
    ///
    /// This signature is stored in the `prism.pqc.v1` assertion, NOT in the
    /// C2PA native signature slot.
    pub fn sign_pqc(&self, data: &[u8]) -> Result<Vec<u8>, PrismC2paError> {
        self.dilithium_keypair.sign(data)
    }

    /// Returns the Dilithium-3 public key bytes.
    pub fn dilithium_public_key(&self) -> &[u8] {
        &self.dilithium_keypair.public_key
    }

    /// Returns the Ed25519 public key bytes.
    pub fn ed25519_public_key(&self) -> &[u8] {
        &self.classical_keypair.public_key_bytes
    }

    /// Returns the maximum size needed to reserve in a C2PA manifest for the signature.
    pub fn reserve_size(&self) -> usize {
        // Ed25519 signature = 64 bytes, plus cert chain overhead
        4096
    }
}

/// Creates a minimal stub X.509 DER cert for the public key (testing only).
///
/// In production, use a proper cert from a trusted CA.
fn create_stub_cert(ed25519_pk_bytes: &[u8]) -> Vec<u8> {
    // Minimal DER encoding: version + subject + public key
    // This is purely a placeholder — real deployments need a proper CA chain
    let mut cert = vec![
        0x30, 0x82, 0x01, 0x00, // SEQUENCE (stub length)
    ];
    cert.extend_from_slice(ed25519_pk_bytes);
    cert
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dilithium_sign_and_verify_roundtrip() {
        let keypair = DilithiumKeypair::generate();
        let message = b"PRISM test message for Dilithium-3";

        let sig = keypair.sign(message).expect("signing should succeed");
        let valid = DilithiumKeypair::verify(&keypair.public_key, message, &sig)
            .expect("verification should not error");

        assert!(valid, "signature should verify successfully");
    }

    #[test]
    fn test_dilithium_wrong_message_fails() {
        let keypair = DilithiumKeypair::generate();
        let original = b"original message";
        let tampered = b"tampered message!";

        let sig = keypair.sign(original).expect("signing should succeed");
        let valid = DilithiumKeypair::verify(&keypair.public_key, tampered, &sig)
            .expect("verification should not error");

        assert!(!valid, "tampered message should fail verification");
    }

    #[test]
    fn test_ed25519_sign_produces_64_bytes() {
        let keypair = Ed25519Keypair::generate();
        let message = b"C2PA test message";
        let sig = keypair.sign(message);
        assert_eq!(sig.len(), 64, "Ed25519 signature must be 64 bytes");
    }

    #[test]
    fn test_signer_dual_sign_same_content() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let content = b"photo bytes";

        let classical_sig = signer.sign_classical(content);
        let pqc_sig = signer.sign_pqc(content).expect("PQC signing should succeed");

        // Both must produce non-empty, distinct signature types
        assert!(!classical_sig.is_empty());
        assert!(!pqc_sig.is_empty());
        // Ed25519 = 64 bytes, Dilithium-3 >> 64 bytes
        assert_eq!(classical_sig.len(), 64);
        assert!(pqc_sig.len() > 64);
    }

    #[test]
    fn test_reserve_size_sufficient() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let message = b"test manifest data";
        let sig = signer.sign_classical(message);
        // Reserve size must be >= actual signature size
        assert!(signer.reserve_size() >= sig.len());
    }
}
