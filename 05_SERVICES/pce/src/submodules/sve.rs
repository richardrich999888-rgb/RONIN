//! SVE — Signature Verification Engine.
//!
//! Verifies an Ed25519 digital signature over SHA-256(content_hash).
//!
//! Real-world use: a news agency signs every photo before publishing.
//! The signature is embedded in EXIF metadata.  SVE extracts it, fetches
//! the signer's public key, and cryptographically confirms the content was
//! not modified after signing.
//!
//! If no signature or public key is provided, returns valid=None (not valid=false).
//! Absence of a signature is common and is NOT treated as evidence of forgery.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};

use super::SveResult;
use crate::models::PceRequest;

pub async fn verify(req: &PceRequest) -> SveResult {
    let signer_id = req.metadata.signer_id.clone();

    let sig_b64 = match &req.metadata.signature {
        Some(s) => s,
        None => {
            return SveResult {
                valid: None,
                signer_id,
                error: Some("no_signature_provided".into()),
            }
        }
    };
    let pk_b64 = match &req.metadata.public_key {
        Some(k) => k,
        None => {
            return SveResult {
                valid: None,
                signer_id,
                error: Some("no_public_key_provided".into()),
            }
        }
    };

    // Decode public key from base64url (32 bytes for Ed25519)
    let pk_bytes = match URL_SAFE_NO_PAD.decode(pk_b64) {
        Ok(b) => b,
        Err(e) => {
            return SveResult {
                valid: Some(false),
                signer_id,
                error: Some(format!("public_key decode error: {e}")),
            }
        }
    };

    if pk_bytes.len() != 32 {
        return SveResult {
            valid: Some(false),
            signer_id,
            error: Some(format!(
                "public_key must be 32 bytes, got {}",
                pk_bytes.len()
            )),
        };
    }

    let pk_arr: [u8; 32] = pk_bytes.try_into().expect("length already checked");

    let verifying_key = match VerifyingKey::from_bytes(&pk_arr) {
        Ok(k) => k,
        Err(e) => {
            return SveResult {
                valid: Some(false),
                signer_id,
                error: Some(format!("invalid public key: {e}")),
            }
        }
    };

    // Decode signature from base64url (64 bytes for Ed25519)
    let sig_bytes = match URL_SAFE_NO_PAD.decode(sig_b64) {
        Ok(b) => b,
        Err(e) => {
            return SveResult {
                valid: Some(false),
                signer_id,
                error: Some(format!("signature decode error: {e}")),
            }
        }
    };

    if sig_bytes.len() != 64 {
        return SveResult {
            valid: Some(false),
            signer_id,
            error: Some(format!(
                "signature must be 64 bytes, got {}",
                sig_bytes.len()
            )),
        };
    }

    let sig_arr: [u8; 64] = sig_bytes.try_into().expect("length already checked");
    let signature = Signature::from_bytes(&sig_arr);

    // Message = SHA-256 digest of the content_hash string.
    // The gateway has already computed content_hash = SHA256(raw_bytes).
    // Signing SHA256(content_hash) gives a compact, deterministic message.
    let message = Sha256::digest(req.content_hash.as_bytes());

    use ed25519_dalek::Verifier;
    match verifying_key.verify(&message, &signature) {
        Ok(()) => SveResult {
            valid: Some(true),
            signer_id,
            error: None,
        },
        Err(e) => SveResult {
            valid: Some(false),
            signer_id,
            error: Some(format!("signature verification failed: {e}")),
        },
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ContentType, PceRequest, ProvenanceMetadata};
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;
    use sha2::{Digest, Sha256};

    fn make_request_with_sig(
        content_hash: &str,
        signing_key: &SigningKey,
        tamper: bool,
    ) -> PceRequest {
        use ed25519_dalek::Signer;

        let message = Sha256::digest(content_hash.as_bytes());
        let sig: Signature = signing_key.sign(&message);

        let mut sig_bytes = sig.to_bytes();
        if tamper {
            sig_bytes[0] ^= 0xFF; // flip first byte
        }

        let pk_bytes = signing_key.verifying_key().to_bytes();

        PceRequest {
            request_id: "test".into(),
            content_hash: content_hash.into(),
            content_type: ContentType::Text,
            metadata: ProvenanceMetadata {
                signature: Some(URL_SAFE_NO_PAD.encode(sig_bytes)),
                public_key: Some(URL_SAFE_NO_PAD.encode(pk_bytes)),
                ..Default::default()
            },
            raw_text: None,
        }
    }

    // TEST 1: valid Ed25519 signature should be accepted
    #[tokio::test]
    async fn test_sve_valid_signature() {
        let signing_key = SigningKey::generate(&mut OsRng);
        let req = make_request_with_sig("abc123deadbeef", &signing_key, false);
        let result = verify(&req).await;
        assert_eq!(result.valid, Some(true), "valid signature must be accepted");
    }

    // TEST 2: tampered signature must be rejected
    #[tokio::test]
    async fn test_sve_tampered_signature() {
        let signing_key = SigningKey::generate(&mut OsRng);
        let req = make_request_with_sig("abc123deadbeef", &signing_key, true);
        let result = verify(&req).await;
        assert_eq!(
            result.valid,
            Some(false),
            "tampered signature must be rejected"
        );
    }

    #[tokio::test]
    async fn test_sve_absent_returns_none() {
        let req = PceRequest {
            request_id: "test".into(),
            content_hash: "abc".into(),
            content_type: ContentType::Text,
            metadata: ProvenanceMetadata::default(),
            raw_text: None,
        };
        let result = verify(&req).await;
        assert_eq!(result.valid, None, "absent signature must return None");
    }
}
