//! CCVL request / response types.

use serde::{Deserialize, Serialize};

// ── Signals (from PRISM, text content only) ───────────────────────────────────

/// Four deterministic risk signals computed by PRISM for text content.
/// Used by the CCVL fusion engine when the primary verdict is UNCERTAIN.
#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Signals {
    /// Shannon entropy over word tokens, normalised 0–1. Higher = more human-like.
    #[serde(default)]
    pub entropy_score: f64,
    /// Normalised std-dev of sentence lengths. Higher = more irregular = human-like.
    #[serde(default)]
    pub sentence_variance: f64,
    /// 5-gram repetition rate. Higher = more AI-like.
    #[serde(default)]
    pub repetition_score: f64,
    /// Mean of punctuation density and paragraph uniformity. Higher = more AI-like.
    #[serde(default)]
    pub structure_score: f64,
}

// ── POST /v1/score ────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct ScoreRequest {
    /// Pipeline trace UUID — echoed back unchanged.
    pub request_id: String,
    /// PRISM ensemble score ∈ [0, 1]; 0 = human, 1 = AI/fake.
    pub prism_score: f64,
    /// Whether AIP identity verification succeeded for this request.
    pub aip_verified: bool,
    /// Content type string: "text" | "image" | "video" | "audio".
    pub content_type: String,
    /// Optional risk signals from PRISM (text content only).
    #[serde(default)]
    pub signals: Signals,

    // ── PCE provenance signals (optional, backward-compatible) ────────────
    /// Aggregate provenance score from PCE ∈ [0.0, 1.0].
    /// Higher = stronger cryptographic provenance evidence.
    /// None if PCE was not run (backward-compatible).
    #[serde(default)]
    pub pce_provenance_score: Option<f64>,

    /// Whether PCE detected an LLM statistical watermark.
    #[serde(default)]
    pub pce_watermark_detected: bool,

    /// Whether the C2PA manifest contains an "ai_generation" action.
    /// If true, the content explicitly admits to being AI-generated.
    #[serde(default)]
    pub pce_c2pa_ai_generation: bool,

    /// Whether PCE found temporal consistency across all timestamps.
    /// None if PCE did not have sufficient timestamp data.
    #[serde(default)]
    pub pce_temporal_consistent: Option<bool>,

    /// NECA Non-Equilibrium Entropy Cognition Analysis score ∈ [0.0, 1.0].
    /// 0.0 = human-like entropy dynamics, 1.0 = AI-like near-equilibrium.
    /// None if NECA was not run or content type not supported.
    ///
    /// PATENT NOTE (NM-P3): Non-Equilibrium Index integration into CCVL fusion.
    /// The combination of thermodynamic entropy analysis (NECA) with probabilistic
    /// ML detection (PRISM) and provenance verification (PCE) in a single weighted
    /// trust score is the novel multi-signal fusion architecture.
    #[serde(default)]
    pub neca_ai_score: Option<f64>,

    // ── Phase 16: NECA sub-signals (echoed back in response) ─────────────
    /// Token entropy from NECA signals (NM-P1).
    #[serde(default)]
    pub neca_token_entropy: Option<f64>,
    /// Free energy from NECA signals (NM-P2).
    #[serde(default)]
    pub neca_free_energy: Option<f64>,
}

/// Exploded weight contributions — every field is what was *actually applied*,
/// not just the configured constant.
#[derive(Debug, Serialize)]
pub struct WeightBreakdown {
    pub prism_weight: f64,
    pub identity_weight: f64,
    pub content_type_penalty: f64,
}

/// Tri-state verdict from the risk engine.
#[derive(Debug, Serialize, Clone, PartialEq)]
pub enum CcvlVerdict {
    #[serde(rename = "AI")]
    Ai,
    #[serde(rename = "HUMAN")]
    Human,
    #[serde(rename = "UNCERTAIN")]
    Uncertain,
}

#[derive(Debug, Serialize)]
pub struct ScoreResponse {
    pub request_id: String,
    /// Composite trust score ∈ [0.0, 1.0].
    pub ccvl_score: f64,
    pub weight_breakdown: WeightBreakdown,
    pub computed_at: String,
    // ── v2 decision fields ─────────────────────────────────────────────────
    /// Tri-state verdict: AI | HUMAN | UNCERTAIN (resolved to AI or HUMAN via fusion + safety bias).
    pub verdict: CcvlVerdict,
    /// Confidence in [0, 1] — distance of prism_score from 0.5, scaled.
    pub confidence: f64,
    /// Risk level: LOW | MEDIUM | HIGH.
    pub risk_level: String,
    /// Human-readable explanation of the decision.
    pub explanation: String,
    /// Final fused score used for the decision (equals prism_score when verdict is clear).
    pub final_score: f64,
    // ── Phase 16: NECA echo-back fields ──────────────────────────────────
    /// NECA AI-score echoed back for gateway use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_score: Option<f64>,
    /// NECA token entropy echoed back (NM-P1).
    pub entropy_variance: f64,
    /// NECA free energy echoed back (NM-P2).
    pub free_energy: f64,
}

// ── GET /health ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub weights: WeightsSnapshot,
}

#[derive(Debug, Serialize)]
pub struct WeightsSnapshot {
    pub prism_weight: f64,
    pub identity_bonus: f64,
    pub video_penalty: f64,
    pub audio_penalty: f64,
}

// ── Error ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}
