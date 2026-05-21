//! Internal HTTP client request / response types.
// Response structs are fully deserialized from upstream JSON for forward-
// compatibility; the gateway only reads a subset of fields today.
#![allow(dead_code)]
//!
//! These structs model exactly what each upstream service sends and receives.
//! They are intentionally separate from kairon-contracts so service-internal
//! field names never leak into the public API.

use serde::{Deserialize, Serialize};

// ── AIP: POST /v1/identity/verify ─────────────────────────────────────────────

#[derive(Serialize)]
pub struct AipVerifyRequest {
    pub token: String,
}

#[derive(Debug, Deserialize)]
pub struct AipVerifyResponse {
    pub valid: bool,
    pub agent_id: String,
    pub agent_type: String,
    pub expired: bool,
    pub reason: Option<String>,
}

// ── PRISM: POST /v1/detect (multipart) ────────────────────────────────────────

/// Risk signals from PRISM (text content only).
#[derive(Debug, Deserialize, Serialize, Default, Clone)]
pub struct PrismSignals {
    #[serde(default)]
    pub entropy_score: f64,
    #[serde(default)]
    pub sentence_variance: f64,
    #[serde(default)]
    pub repetition_score: f64,
    #[serde(default)]
    pub structure_score: f64,
}

/// Subset of PRISM's `DetectResponse` that the gateway needs.
/// All other fields are ignored via serde `#[serde(default)]`.
#[derive(Debug, Deserialize)]
pub struct PrismDetectResponse {
    pub prism_score: f64,
    /// SHA-256 of the raw bytes as computed by PRISM.
    pub content_hash: String,
    /// Backend name: "torch", "onnx", "synthetic", etc.
    #[serde(default = "default_model_backend")]
    pub model_backend: String,
    #[serde(default)]
    pub processing_ms: i64,
    #[serde(default)]
    pub insufficient_data: bool,
    /// Risk signals (text only — absent for image/video).
    #[serde(default)]
    pub signals: Option<PrismSignals>,
}

fn default_model_backend() -> String {
    "unknown".to_owned()
}

// ── CCVL: POST /v1/score ──────────────────────────────────────────────────────

/// Provenance metadata forwarded to PCE.  All fields are optional
/// because the gateway's multipart form does not include provenance metadata
/// in the Phase 14 implementation.  Phase 15 will extend the form.
#[derive(Serialize, Default)]
pub struct PceMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c2pa_manifest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claimed_timestamp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exif_timestamp: Option<String>,
}

/// Request to POST /v1/provenance/evaluate on PCE.
#[derive(Serialize)]
pub struct PceEvaluateRequest {
    pub request_id: String,
    pub content_hash: String,
    pub content_type: String,
    pub metadata: PceMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_text: Option<String>,
}

/// Subset of PCE's PceResponse that the gateway consumes.
#[derive(Debug, Deserialize, Default)]
pub struct PceEvaluateResponse {
    #[serde(default)]
    pub provenance_score: f64,
    #[serde(default)]
    pub signature_valid: Option<bool>,
    #[serde(default)]
    pub c2pa_valid: Option<bool>,
    #[serde(default)]
    pub c2pa_ai_generation_present: bool,
    #[serde(default)]
    pub content_hash_seen_before: bool,
    #[serde(default)]
    pub watermark_detected: bool,
    #[serde(default)]
    pub watermark_type: Option<String>,
    #[serde(default)]
    pub watermark_confidence: f64,
    #[serde(default)]
    pub source_trust: Option<f64>,
    #[serde(default)]
    pub temporal_consistent: Option<bool>,
    #[serde(default)]
    pub temporal_anomalies: Vec<String>,
    #[serde(default)]
    pub submodule_timeouts: Vec<String>,
    #[serde(default = "default_evaluated_at")]
    pub evaluated_at: String,
}

fn default_evaluated_at() -> String {
    String::new()
}

/// Request to POST /v1/entropy/analyze on NECA.
#[derive(Serialize)]
pub struct NecaAnalyzeRequest {
    pub request_id: String,
    pub content_type: String,
    pub content_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_text: Option<String>,
}

/// Thermodynamic signal sub-struct from NECA (Phase 16 — exposed externally).
#[derive(Debug, Deserialize, Default, Clone)]
pub struct NecaSignals {
    #[serde(default)]
    pub token_entropy: f64,
    #[serde(default)]
    pub free_energy: f64,
    #[serde(default)]
    pub entropy_production: f64,
}

/// Subset of NECA's NecaResponse that the gateway consumes.
#[derive(Debug, Deserialize, Default)]
pub struct NecaAnalyzeResponse {
    /// Primary NECA output: 0.0 = human-like, 1.0 = AI-like.
    #[serde(default)]
    pub neca_ai_score: f64,
    #[serde(default)]
    pub neca_human_score: f64,
    #[serde(default)]
    pub content_type_supported: bool,
    #[serde(default = "default_evaluated_at")]
    pub evaluated_at: String,
    /// Thermodynamic signal breakdown (Phase 16 — exposed in response).
    #[serde(default)]
    pub signals: Option<NecaSignals>,
}

#[derive(Serialize)]
pub struct CcvlScoreRequest {
    pub request_id: String,
    pub prism_score: f64,
    pub aip_verified: bool,
    pub content_type: String,
    /// Risk signals forwarded from PRISM for CCVL fusion.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signals: Option<PrismSignals>,
    // ── PCE provenance signals ─────────────────────────────────────────────
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pce_provenance_score: Option<f64>,
    #[serde(default)]
    pub pce_watermark_detected: bool,
    #[serde(default)]
    pub pce_c2pa_ai_generation: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pce_temporal_consistent: Option<bool>,
    // ── NECA entropy signal ────────────────────────────────────────────────
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_ai_score: Option<f64>,
    // Phase 16: NECA sub-signals passed to CCVL for echo-back in response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_token_entropy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_free_energy: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct CcvlScoreResponse {
    pub request_id: String,
    pub ccvl_score: f64,
    pub weight_breakdown: CcvlWeightBreakdown,
    pub computed_at: String,
    // v2 decision fields
    #[serde(default)]
    pub verdict: String,
    #[serde(default)]
    pub confidence: f64,
    #[serde(default)]
    pub risk_level: String,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub final_score: f64,
    // Phase 16: NECA signals echoed back from CCVL
    #[serde(default)]
    pub neca_score: Option<f64>,
    #[serde(default)]
    pub entropy_variance: f64,
    #[serde(default)]
    pub free_energy: f64,
}

#[derive(Debug, Deserialize)]
pub struct CcvlWeightBreakdown {
    pub prism_weight: f64,
    pub identity_weight: f64,
    pub content_type_penalty: f64,
}

// ── VCP: POST /v1/proof/generate ─────────────────────────────────────────────

#[derive(Serialize)]
pub struct VcpGenerateRequest {
    pub request_id: String,
    pub content_hash: String,
    pub prism_score: f64,
    pub ccvl_score: f64,
    pub aip_token_jti: String,
    pub prism_model_version: String,
    pub timestamp: String,
}

#[derive(Debug, Deserialize)]
pub struct VcpGenerateResponse {
    pub content_classification_hash: String,
    pub transaction_proof_hash: String,
    pub canonical_input: String,
    pub model_version: String,
    pub generated_at: String,
}

// ── Chrono: POST /v1/trace/begin ─────────────────────────────────────────────

#[derive(Serialize)]
pub struct ChronoBeginRequest {
    pub trace_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct ChronoBeginResponse {
    pub trace_id: String,
    pub started_at: String,
}

// ── Chrono: POST /v1/trace/append ────────────────────────────────────────────

/// NM-A4: delegation binding passed to Chrono so it is included in the entry hash.
#[derive(Serialize, Clone)]
pub struct DelegationBinding {
    pub delegation_id: String,
    pub delegatee_id: String,
}

#[derive(Serialize)]
pub struct ChronoAppendRequest {
    pub trace_id: String,
    pub event: String,
    pub data: serde_json::Value,
    /// Optional delegation binding — when present, included in Chrono entry hash (NM-A4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delegation_binding: Option<DelegationBinding>,
}

#[derive(Debug, Deserialize)]
pub struct ChronoAppendResponse {
    pub trace_id: String,
    pub sequence: u64,
    pub entry_hash: String,
    pub appended_at: String,
}

// ── Shared error body ─────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct ErrorBody {
    pub error: String,
}

// ── Gateway health ────────────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub pipeline: PipelineInfo,
}

#[derive(Serialize)]
pub struct PipelineInfo {
    pub aip_url: String,
    pub ccvl_url: String,
    pub vcp_url: String,
    pub chrono_url: String,
    pub prism_url: String,
    pub pce_url: String,
    pub neca_url: String,
}

// ── GET /v1/health/full ───────────────────────────────────────────────────────

#[derive(Serialize)]
pub struct FullHealthResponse {
    pub gateway: &'static str,
    pub prism: &'static str,
    pub pce: &'static str,
    pub neca: &'static str,
    pub aip: &'static str,
    pub ccvl: &'static str,
    pub vcp: &'static str,
    pub chrono: &'static str,
    pub overall: &'static str,
}
