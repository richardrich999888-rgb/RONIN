//! PCE request / response types.
//!
//! These types are PCE-internal only.  The gateway wraps PceResponse
//! into the top-level TrustResponse as an optional provenance_detail field.

use serde::{Deserialize, Serialize};

// ── Content type ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Image,
    Video,
    Text,
    Audio,
}

// ── Inbound request ───────────────────────────────────────────────────────────

/// Input to the PCE service.
/// All metadata fields are optional — PCE degrades gracefully
/// when provenance signals are absent. Absence is itself evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PceRequest {
    /// UUID v4 for this pipeline evaluation — echoed back in the response.
    pub request_id: String,

    /// SHA-256 hex digest of the raw content bytes, computed by the gateway.
    pub content_hash: String,

    /// "image" | "video" | "text" | "audio"
    pub content_type: ContentType,

    /// Provenance metadata accompanying the content.
    pub metadata: ProvenanceMetadata,

    /// Raw text content, required for LLM statistical watermark detection.
    /// Only populated for content_type = Text.
    #[serde(default)]
    pub raw_text: Option<String>,
}

/// Metadata submitted alongside content for provenance verification.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProvenanceMetadata {
    /// Base64url-encoded Ed25519 signature over SHA-256(content_hash).
    #[serde(default)]
    pub signature: Option<String>,

    /// Base64url-encoded Ed25519 public key for signature verification.
    #[serde(default)]
    pub public_key: Option<String>,

    /// Human-readable signer name/ID (e.g. "Reuters", "PIB").
    #[serde(default)]
    pub signer_id: Option<String>,

    /// JSON-encoded C2PA manifest string.
    #[serde(default)]
    pub c2pa_manifest: Option<String>,

    /// URL where the content was originally published.
    #[serde(default)]
    pub source_url: Option<String>,

    /// ISO 8601 timestamp claimed by the submitter for the content capture.
    #[serde(default)]
    pub claimed_timestamp: Option<String>,

    /// ISO 8601 timestamp extracted from EXIF or container metadata.
    #[serde(default)]
    pub exif_timestamp: Option<String>,
}

// ── C2PA chain actor ──────────────────────────────────────────────────────────

/// One step in a C2PA provenance chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct C2paActor {
    /// Name or identifier of the actor (e.g. "Nikon Z9", "Adobe Lightroom").
    pub actor: String,

    /// Action taken: "capture" | "edit" | "ai_generation" | "publish" | other.
    pub action: String,

    /// ISO 8601 timestamp of this action, if present in the manifest.
    #[serde(default)]
    pub timestamp: Option<String>,

    /// Whether this actor's entry in the manifest carried a valid signature.
    pub signature_valid: bool,
}

// ── Previous evaluation record ────────────────────────────────────────────────

/// Record of a previous evaluation found via CHA content hash lookup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousEval {
    /// ISO 8601 timestamp of the previous evaluation.
    pub evaluated_at: String,
    /// Verdict from the previous evaluation (e.g. "AI", "HUMAN", "UNCERTAIN").
    pub verdict: String,
    /// Content classification hash from the previous evaluation (tamper-evident anchor).
    pub content_classification_hash: String,
}

// ── Outbound response ─────────────────────────────────────────────────────────

/// Provenance evaluation result returned by POST /v1/provenance/evaluate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PceResponse {
    /// Echoes request_id.
    pub request_id: String,

    /// Aggregate provenance score ∈ [0.0, 1.0].
    /// 0.5 = neutral (no provenance metadata provided or all signals null).
    /// Higher = stronger provenance evidence; lower = provenance concerns.
    ///
    /// PATENT NOTE (PCE-NM-7): This score is the novel composition of six independent
    /// provenance signals into a single calibrated provenance probability.
    /// No existing content authenticity system combines all six signals.
    pub provenance_score: f64,

    // ── SVE ───────────────────────────────────────────────────────────────
    /// Whether the Ed25519 signature was valid. None if no signature provided.
    pub signature_valid: Option<bool>,

    /// Signer identifier echoed from request metadata.
    pub signer_id: Option<String>,

    // ── C2PA ─────────────────────────────────────────────────────────────
    /// Whether the C2PA manifest is structurally valid. None if no manifest.
    pub c2pa_valid: Option<bool>,

    /// Whether the C2PA chain contains an "ai_generation" action.
    /// True means the content admits to being AI-generated.
    pub c2pa_ai_generation_present: bool,

    /// Actors in the C2PA provenance chain (empty if no manifest).
    pub c2pa_chain: Vec<C2paActor>,

    // ── CHA ───────────────────────────────────────────────────────────────
    /// Whether this content_hash was found in the Chrono audit log.
    pub content_hash_seen_before: bool,

    /// Details of the previous evaluation, if the hash was seen before.
    pub previous_evaluation: Option<PreviousEval>,

    // ── WDE ───────────────────────────────────────────────────────────────
    /// Whether any watermark was detected.
    pub watermark_detected: bool,

    /// "llm_statistical" | "perceptual" | "c2pa_embedded"
    pub watermark_type: Option<String>,

    /// Confidence in watermark detection ∈ [0.0, 1.0].
    pub watermark_confidence: f64,

    // ── SrVE ─────────────────────────────────────────────────────────────
    /// Trust score for the source domain ∈ [0.0, 1.0]. None if no source_url.
    pub source_trust: Option<f64>,

    /// Whether the source domain responded to HTTPS. None if no source_url.
    pub source_verified: Option<bool>,

    // ── TCE ───────────────────────────────────────────────────────────────
    /// Whether all timestamps are internally consistent. None if insufficient data.
    pub temporal_consistent: Option<bool>,

    /// List of temporal anomalies detected (empty if none).
    pub temporal_anomalies: Vec<String>,

    // ── Diagnostics ───────────────────────────────────────────────────────
    /// Names of submodules that timed out during this evaluation.
    pub submodule_timeouts: Vec<String>,

    /// ISO 8601 timestamp when this evaluation completed.
    pub evaluated_at: String,
}

// ── Health ────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
}

// ── Error body ────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}
