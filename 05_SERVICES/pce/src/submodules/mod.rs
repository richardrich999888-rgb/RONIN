//! PCE submodules — each implements one provenance signal.
//!
//! All submodules are pure async functions with no shared state.
//! The handler calls them concurrently via tokio::join! with per-submodule timeouts.

pub mod c2pa;
pub mod cha;
pub mod srve;
pub mod sve;
pub mod tce;
pub mod wde;

// ── Shared result types ───────────────────────────────────────────────────────

/// Result from SVE — Ed25519 signature verification.
#[derive(Debug, Default)]
pub struct SveResult {
    /// None if no signature/public_key was provided.
    pub valid: Option<bool>,
    /// Human-readable signer name/ID echoed from request metadata.
    pub signer_id: Option<String>,
    /// Set when absent or when a decode/verification error occurs.
    pub error: Option<String>,
}

/// Result from C2PA — manifest chain validation.
#[derive(Debug, Default)]
pub struct C2paResult {
    /// None if no manifest was provided.
    pub valid: Option<bool>,
    /// True if any actor in the chain has action = "ai_generation".
    pub ai_generation_present: bool,
    pub chain: Vec<crate::models::C2paActor>,
    /// Reason for invalidity, if applicable.
    pub error: Option<String>,
}

/// Result from CHA — content hash anchoring.
#[derive(Debug, Default)]
pub struct ChaResult {
    pub seen_before: bool,
    pub previous: Option<crate::models::PreviousEval>,
}

/// Result from WDE — watermark detection.
#[derive(Debug, Default)]
pub struct WdeResult {
    pub detected: bool,
    /// "llm_statistical" | "perceptual" | "c2pa_embedded"
    pub watermark_type: Option<String>,
    pub confidence: f64,
    /// Raw z-score from the hypothesis test (LLM statistical only).
    pub z_score: Option<f64>,
    /// Set when raw_text is missing or tokens are insufficient.
    pub error: Option<String>,
}

/// Result from SrVE — source verification.
#[derive(Debug, Default)]
pub struct SrveResult {
    /// None if no source_url was provided.
    pub trust: Option<f64>,
    /// None if no source_url was provided.
    pub verified: Option<bool>,
    /// "high" | "unknown" | "low"
    pub tier: Option<String>,
    /// Set if no source_url was provided.
    pub error: Option<String>,
}

/// Result from TCE — temporal consistency.
#[derive(Debug, Default)]
pub struct TceResult {
    /// None if insufficient timestamp data.
    pub consistent: Option<bool>,
    pub anomalies: Vec<String>,
    /// Set when no timestamp data was available to check.
    pub error: Option<String>,
}
