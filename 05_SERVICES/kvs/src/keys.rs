//! Key store management for KVS.
//!
//! Loads Ed25519 public verification keys from:
//!   1. KVS_KEYS_DIR environment variable (directory of hex-encoded key files)
//!   2. Gateway's signing key file (auto-derives public key)
//!   3. Inline via KVS_PUBLIC_KEY_HEX env var
//!
//! Keys are immutable after startup — no runtime mutation.

use std::path::Path;

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::VerifyingKey;
use sha2::{Digest, Sha256};

use crate::types::{KeyInfo, KeyStatus, KeysResponse};

/// Immutable store of Ed25519 verification keys.
#[derive(Debug, Clone)]
pub struct KeyStore {
    keys: Vec<KeyInfo>,
    issuer: String,
}

impl KeyStore {
    /// Create a key store from environment configuration.
    ///
    /// Tries, in order:
    ///   1. KVS_PUBLIC_KEY_HEX — single hex-encoded 32-byte public key
    ///   2. KVS_GATEWAY_KEY_PATH — path to Gateway's PRIVATE key file (derives public)
    ///   3. Fallback empty store (service starts, but /ready returns not ready)
    pub fn from_env() -> Self {
        let issuer = std::env::var("KVS_ISSUER")
            .unwrap_or_else(|_| "kairon.vanian.tech".to_owned());

        let mut keys = Vec::new();

        // Source 1: explicit public key hex
        if let Ok(hex_key) = std::env::var("KVS_PUBLIC_KEY_HEX") {
            if let Some(info) = Self::parse_public_key_hex(&hex_key, "kairon-env-key") {
                tracing::info!(kid = %info.kid, "loaded public key from KVS_PUBLIC_KEY_HEX");
                keys.push(info);
            }
        }

        // Source 2: derive from Gateway's private signing key
        if let Ok(path) = std::env::var("KVS_GATEWAY_KEY_PATH") {
            if let Some(info) = Self::load_from_gateway_key(&path) {
                tracing::info!(kid = %info.kid, path = %path, "derived public key from gateway signing key");
                keys.push(info);
            }
        }

        // Source 3: try default gateway key path
        let default_paths = [
            "results/gateway-kts-signing.key",
            "../gateway/kts-signing.key",
        ];
        if keys.is_empty() {
            for dp in &default_paths {
                if let Some(info) = Self::load_from_gateway_key(dp) {
                    tracing::info!(kid = %info.kid, path = %dp, "derived public key from default gateway key path");
                    keys.push(info);
                    break;
                }
            }
        }

        if keys.is_empty() {
            tracing::warn!("no verification keys loaded — set KVS_PUBLIC_KEY_HEX or KVS_GATEWAY_KEY_PATH");
        }

        Self { keys, issuer }
    }

    /// Create a key store with a single known public key (for testing).
    pub fn with_key(public_key_bytes: &[u8; 32], kid: &str) -> Self {
        let info = Self::key_info_from_bytes(public_key_bytes, kid);
        Self {
            keys: vec![info],
            issuer: "kairon.test".to_owned(),
        }
    }

    pub fn keys_response(&self) -> KeysResponse {
        KeysResponse {
            issuer: self.issuer.clone(),
            keys: self.keys.clone(),
        }
    }

    pub fn key_count(&self) -> usize {
        self.keys.len()
    }

    /// Look up a key by fingerprint (SHA-256 of raw public key bytes).
    pub fn find_by_fingerprint(&self, fp: &str) -> Option<&KeyInfo> {
        self.keys.iter().find(|k| k.fingerprint == fp)
    }

    /// Get the first active key (for display in verification results).
    pub fn active_key_id(&self) -> Option<&str> {
        self.keys
            .iter()
            .find(|k| k.status == KeyStatus::Active)
            .map(|k| k.kid.as_str())
    }

    // ── Internal helpers ──────────────────────────────────────────────────────

    fn parse_public_key_hex(hex_str: &str, kid: &str) -> Option<KeyInfo> {
        let bytes = hex::decode(hex_str.trim()).ok()?;
        let arr: [u8; 32] = bytes.as_slice().try_into().ok()?;
        // Validate it's a valid Ed25519 public key
        VerifyingKey::from_bytes(&arr).ok()?;
        Some(Self::key_info_from_bytes(&arr, kid))
    }

    fn load_from_gateway_key(path: &str) -> Option<KeyInfo> {
        let raw = std::fs::read_to_string(path).ok()?;
        let trimmed = raw.trim();
        let secret_bytes = hex::decode(trimmed).ok()?;
        let arr: [u8; 32] = secret_bytes.as_slice().try_into().ok()?;
        let signing_key = ed25519_dalek::SigningKey::from_bytes(&arr);
        let public_bytes = signing_key.verifying_key().to_bytes();
        Some(Self::key_info_from_bytes(&public_bytes, "kairon-prod-2026-01"))
    }

    fn key_info_from_bytes(public_key: &[u8; 32], kid: &str) -> KeyInfo {
        let fingerprint = hex::encode(Sha256::digest(public_key));
        KeyInfo {
            kid: kid.to_owned(),
            alg: "Ed25519".to_owned(),
            public_key_hex: hex::encode(public_key),
            public_key_b64: STANDARD.encode(public_key),
            fingerprint,
            status: KeyStatus::Active,
            activated_at: chrono::Utc::now().to_rfc3339(),
            expires_at: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    use rand::rngs::OsRng;

    #[test]
    fn test_key_store_with_key() {
        let sk = SigningKey::generate(&mut OsRng);
        let pk = sk.verifying_key().to_bytes();
        let store = KeyStore::with_key(&pk, "test-key-1");
        assert_eq!(store.key_count(), 1);
        let resp = store.keys_response();
        assert_eq!(resp.keys[0].kid, "test-key-1");
        assert_eq!(resp.keys[0].alg, "Ed25519");
        assert_eq!(resp.keys[0].status, KeyStatus::Active);
    }

    #[test]
    fn test_find_by_fingerprint() {
        let sk = SigningKey::generate(&mut OsRng);
        let pk = sk.verifying_key().to_bytes();
        let store = KeyStore::with_key(&pk, "test-key-2");
        let fp = hex::encode(Sha256::digest(&pk));
        assert!(store.find_by_fingerprint(&fp).is_some());
        assert!(store.find_by_fingerprint("deadbeef").is_none());
    }

    #[test]
    fn test_key_info_deterministic() {
        let pk = [42u8; 32];
        let info1 = KeyStore::key_info_from_bytes(&pk, "k1");
        let info2 = KeyStore::key_info_from_bytes(&pk, "k1");
        assert_eq!(info1.public_key_hex, info2.public_key_hex);
        assert_eq!(info1.fingerprint, info2.fingerprint);
        assert_eq!(info1.public_key_b64, info2.public_key_b64);
    }

    #[test]
    fn test_active_key_id() {
        let pk = [7u8; 32];
        let store = KeyStore::with_key(&pk, "my-key");
        assert_eq!(store.active_key_id(), Some("my-key"));
    }
}
