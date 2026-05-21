//! KVS request / response types.
//!
//! All structs derive Serialize, Deserialize, Clone, Debug per KAIRON convention.

use serde::{Deserialize, Serialize};

// ── Key distribution ──────────────────────────────────────────────────────────

/// Status of a signing key in the key store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyStatus {
    Active,
    Rotated,
    Revoked,
}

/// Metadata for a single Ed25519 verification key.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyInfo {
    /// Key identifier (e.g. "kairon-prod-2026-01").
    pub kid: String,
    /// Algorithm — always "Ed25519".
    pub alg: String,
    /// Hex-encoded 32-byte Ed25519 public key.
    pub public_key_hex: String,
    /// Base64-encoded 32-byte Ed25519 public key (for JWKS compat).
    pub public_key_b64: String,
    /// SHA-256 fingerprint of the raw public key bytes.
    pub fingerprint: String,
    pub status: KeyStatus,
    pub activated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
}

/// GET /v1/keys response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeysResponse {
    pub issuer: String,
    pub keys: Vec<KeyInfo>,
}

// ── Verification ──────────────────────────────────────────────────────────────

/// POST /v1/verify request body — a raw KTS v1 artifact.
/// Accepted as raw JSON (the client POSTs the KTS response directly).
pub type VerifyRequest = serde_json::Value;

/// Result of a single verification check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckDetail {
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// POST /v1/verify response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyResponse {
    pub verified: bool,
    pub verification_id: String,
    pub checks: VerifyChecks,
    /// Total verification time in microseconds.
    pub verification_us: u64,
}

/// Individual check results matching the spec's 5-check structure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyChecks {
    pub signature_valid: CheckDetail,
    pub proof_hash_valid: CheckDetail,
    pub decision_hash_valid: CheckDetail,
    pub temporal_valid: CheckDetail,
    pub content_hash_format: CheckDetail,
}

// ── Health ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub keys_loaded: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse {
    pub ready: bool,
    pub keys_loaded: usize,
}
