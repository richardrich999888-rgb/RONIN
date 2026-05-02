//! VCP request / response types.

use serde::{Deserialize, Serialize};

// ── POST /v1/proof/generate ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct GenerateRequest {
    pub request_id: String,
    /// SHA-256 hex of the content being verified.
    pub content_hash: String,
    /// PRISM AI-detection score ∈ [0.0, 1.0].
    /// Included in the content_classification_hash — score tampering is detectable.
    pub prism_score: f64,
    /// CCVL composite trust score ∈ [0.0, 1.0].
    pub ccvl_score: f64,
    /// JTI claim from the AIP token that authenticated this request.
    /// NOT included in content_classification_hash (per-token, non-deterministic).
    #[allow(dead_code)]
    pub aip_token_jti: String,
    /// PRISM model version string (e.g. "prism-v0.2.0").
    pub prism_model_version: String,
    /// ISO 8601 timestamp of when the pipeline evaluation started.
    pub timestamp: String,
}

#[derive(Debug, Serialize)]
pub struct GenerateResponse {
    /// SHA3-256 of content-only fields: content_hash + prism_score + ccvl_score + model_version.
    ///
    /// Excludes request_id, JTI, and timestamp.
    /// Two evaluations of identical content bytes with the same deployed model
    /// always produce the same content_classification_hash.
    ///
    /// PATENT CLAIM: this is the cryptographic proof that a specific AI inference
    /// (content_hash + model_version) produced a specific result (prism_score +
    /// ccvl_score). Any auditor can independently recompute it from `canonical_input`.
    ///
    /// Use cases:
    ///   - Prove "same content = same classification" without revealing per-request metadata.
    ///   - Cache / deduplication key for downstream consumers.
    ///   - STQC reproducibility proof: given canonical_input, SHA3-256 → this hash.
    pub content_classification_hash: String,

    /// SHA3-256 of "content_classification_hash={}&timestamp={}&request_id={}".
    ///
    /// Anchors this specific evaluation instance in the Chrono audit chain.
    /// Expected to differ per evaluation even for identical content.
    /// The transaction hash builds on the content_classification_hash — it
    /// does not lose the inference fingerprint, but adds temporal uniqueness.
    pub transaction_proof_hash: String,

    /// The exact string that was hashed to produce `content_classification_hash`.
    ///
    /// Format: "content_hash={}&prism_score={:.6}&ccvl_score={:.6}&model_version={}"
    ///
    /// Stored by callers for independent verification:
    ///   SHA3-256(canonical_input) == content_classification_hash
    pub canonical_input: String,

    /// The PRISM model version used in this evaluation (echoed from request).
    pub model_version: String,

    pub generated_at: String,
}

// ── GET /v1/proof/verify ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct VerifyQuery {
    /// The content_classification_hash to verify.
    pub content_classification_hash: String,
    /// The canonical_input string: recompute SHA3-256 and compare.
    pub canonical_input: String,
}

#[derive(Debug, Serialize)]
pub struct VerifyResponse {
    pub valid: bool,
    /// Always "content_classification" — identifies which hash type was verified.
    pub hash_type: String,
}

// ── GET /health ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub hash_algorithm: &'static str,
}

// ── Error ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}
