//! Ed25519 keypair management for Chrono export signing.
//!
//! Key lifecycle:
//!   1. On startup, look for a seed file at `CHRONO_KEY_PATH`.
//!   2. If found, load the 32-byte seed (base64-encoded) and reconstruct the keypair.
//!   3. If not found, generate a new keypair and persist the seed.
//!
//! The seed file is chmod 600 on Unix.  The private key is NEVER logged.
//! Only the public key (SPKI PEM) is exposed via GET /v1/trace/public-key.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

// ── DER/PEM helpers ───────────────────────────────────────────────────────────
//
// PKCS#8 PrivateKeyInfo (48 bytes total, RFC 8410):
//   SEQUENCE (46) {
//     INTEGER 0                        -- version = v1
//     SEQUENCE { OID 1.3.101.112 }    -- AlgorithmIdentifier for Ed25519
//     OCTET STRING (34) {
//       OCTET STRING (32) { seed }    -- Ed25519PrivateKey
//     }
//   }
//
// SPKI SubjectPublicKeyInfo (44 bytes total, RFC 8410):
//   SEQUENCE (42) {
//     SEQUENCE { OID 1.3.101.112 }    -- AlgorithmIdentifier for Ed25519
//     BIT STRING (33) { 0x00, pubkey }
//   }

#[allow(dead_code)]
fn seed_to_pkcs8_der(seed: &[u8; 32]) -> [u8; 48] {
    let mut der = [0u8; 48];
    der[..16].copy_from_slice(&[
        0x30, 0x2e, // SEQUENCE, length 46
        0x02, 0x01, 0x00, // INTEGER 0  (version = v1)
        0x30, 0x05, // SEQUENCE, length 5
        0x06, 0x03, 0x2b, 0x65, 0x70, // OID 1.3.101.112 (Ed25519)
        0x04, 0x22, // OCTET STRING, length 34
        0x04, 0x20, // OCTET STRING, length 32
    ]);
    der[16..].copy_from_slice(seed);
    der
}

fn pubkey_to_spki_der(pubkey: &[u8; 32]) -> [u8; 44] {
    let mut der = [0u8; 44];
    der[..12].copy_from_slice(&[
        0x30, 0x2a, // SEQUENCE, length 42
        0x30, 0x05, // SEQUENCE, length 5
        0x06, 0x03, 0x2b, 0x65, 0x70, // OID 1.3.101.112 (Ed25519)
        0x03, 0x21, // BIT STRING, length 33
        0x00, // 0 unused bits
    ]);
    der[12..].copy_from_slice(pubkey);
    der
}

pub fn der_to_pem(der: &[u8], label: &str) -> String {
    let b64 = B64.encode(der);
    let wrapped = b64
        .as_bytes()
        .chunks(64)
        .map(|c| std::str::from_utf8(c).unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    format!("-----BEGIN {label}-----\n{wrapped}\n-----END {label}-----\n")
}

// ── KeyPair ───────────────────────────────────────────────────────────────────

pub struct KeyPair {
    /// 32-byte Ed25519 seed — NEVER printed or logged.
    seed: [u8; 32],

    /// Raw signing key — used to sign export documents.
    signing_key: SigningKey,

    /// SPKI PEM — returned from GET /v1/trace/public-key.
    pub public_pem: String,

    /// SHA-256 of the raw 32-byte public key, hex-encoded.
    pub fingerprint: String,
}

impl KeyPair {
    fn from_seed(seed: [u8; 32]) -> Self {
        let signing_key = SigningKey::from_bytes(&seed);
        let verifying_key: VerifyingKey = signing_key.verifying_key();

        let public_pem = der_to_pem(&pubkey_to_spki_der(verifying_key.as_bytes()), "PUBLIC KEY");
        let fingerprint = hex::encode(Sha256::digest(verifying_key.as_bytes()));

        KeyPair {
            seed,
            signing_key,
            public_pem,
            fingerprint,
        }
    }

    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        let seed: [u8; 32] = *signing_key.as_bytes();
        Self::from_seed(seed)
    }

    pub fn load_or_generate(key_path: &str) -> Self {
        let path = Path::new(key_path);

        if path.exists() {
            match Self::load_from_file(key_path) {
                Ok(kp) => {
                    tracing::info!(
                        key_path,
                        fingerprint = %kp.fingerprint,
                        "Loaded Chrono Ed25519 keypair from disk"
                    );
                    return kp;
                }
                Err(e) => {
                    tracing::warn!(
                        key_path,
                        error = %e,
                        "Failed to load key file — generating new keypair"
                    );
                }
            }
        }

        let kp = Self::generate();
        match kp.save_to_file(key_path) {
            Ok(()) => tracing::info!(
                key_path,
                fingerprint = %kp.fingerprint,
                "Generated new Chrono Ed25519 keypair and persisted to disk"
            ),
            Err(e) => tracing::error!(
                key_path,
                error = %e,
                "Could not persist key to disk — key is ephemeral this session"
            ),
        }
        kp
    }

    fn load_from_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let raw = fs::read_to_string(path)?;
        let seed_bytes = B64.decode(raw.trim())?;
        let seed: [u8; 32] = seed_bytes
            .try_into()
            .map_err(|_| "seed file must contain exactly 32 bytes (base64-encoded)")?;
        Ok(Self::from_seed(seed))
    }

    pub fn save_to_file(&self, path: &str) -> std::io::Result<()> {
        // Local-dev key storage only; not a multi-tenant production key-management design.
        fs::write(path, B64.encode(self.seed))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(path)?.permissions();
            perms.set_mode(0o600);
            fs::set_permissions(path, perms)?;
        }
        Ok(())
    }

    /// Sign `message` bytes; returns the 64-byte signature, base64-encoded.
    pub fn sign_b64(&self, message: &[u8]) -> String {
        let sig: Signature = self.signing_key.sign(message);
        B64.encode(sig.to_bytes())
    }

    /// Raw 32-byte public key bytes.
    pub fn public_key_bytes(&self) -> [u8; 32] {
        *self.signing_key.verifying_key().as_bytes()
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Verifier, VerifyingKey};

    // ── Test 1: generated signature verifies with matching public key ──────────

    #[test]
    fn test_sign_and_verify() {
        let kp = KeyPair::generate();
        let message = b"chrono-export-payload";

        let sig_b64 = kp.sign_b64(message);
        let sig_bytes = B64.decode(&sig_b64).unwrap();
        let sig = Signature::from_bytes(sig_bytes.as_slice().try_into().unwrap());

        let verifying_key = VerifyingKey::from_bytes(&kp.public_key_bytes()).unwrap();
        assert!(verifying_key.verify(message, &sig).is_ok());
    }

    // ── Test 2: signature does NOT verify with a different keypair ─────────────

    #[test]
    fn test_wrong_key_fails() {
        let kp1 = KeyPair::generate();
        let kp2 = KeyPair::generate();

        let sig_b64 = kp1.sign_b64(b"payload");
        let sig_bytes = B64.decode(&sig_b64).unwrap();
        let sig = Signature::from_bytes(sig_bytes.as_slice().try_into().unwrap());

        let wrong_key = VerifyingKey::from_bytes(&kp2.public_key_bytes()).unwrap();
        assert!(wrong_key.verify(b"payload", &sig).is_err());
    }

    // ── Test 3: DER/PEM round-trip produces valid SPKI PEM ────────────────────

    #[test]
    fn test_public_pem_format() {
        let kp = KeyPair::generate();
        assert!(kp.public_pem.starts_with("-----BEGIN PUBLIC KEY-----\n"));
        assert!(kp.public_pem.ends_with("-----END PUBLIC KEY-----\n"));
    }

    // ── Test 4: fingerprint is 64-char hex string ─────────────────────────────

    #[test]
    fn test_fingerprint_format() {
        let kp = KeyPair::generate();
        assert_eq!(kp.fingerprint.len(), 64);
        assert!(kp.fingerprint.chars().all(|c| c.is_ascii_hexdigit()));
    }

    // ── Test 5: load_or_generate roundtrip via temp seed file ─────────────────

    #[test]
    fn test_persist_and_reload() {
        let dir = tempfile::tempdir().unwrap();
        let key_path = dir.path().join("chrono.key");
        let path_str = key_path.to_str().unwrap();

        let kp1 = KeyPair::generate();
        kp1.save_to_file(path_str).unwrap();

        let kp2 = KeyPair::load_or_generate(path_str);
        assert_eq!(kp1.fingerprint, kp2.fingerprint);
        assert_eq!(kp1.public_pem, kp2.public_pem);
    }
}
