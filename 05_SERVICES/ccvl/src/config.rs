//! Weight configuration for the CCVL scoring formula.
//!
//! All weights are loaded from environment variables at startup.
//! If a variable is absent or unparseable, the documented default is used.
//!
//! Rationale for each weight:
//!
//! PRISM_WEIGHT (0.70)
//!   PRISM is the primary AI-content detector — its ensemble score is the
//!   strongest signal.  70 % of the maximum possible trust score flows through
//!   here so a clean PRISM result can drive near-full trust on its own.
//!
//! IDENTITY_BONUS (0.15)
//!   AIP-verified identity adds 15 percentage points.  A verified agent is
//!   accountable; an unverified submission has no identity guarantee.
//!   Capped at 0.15 so identity alone cannot rescue content that PRISM flags.
//!
//! VIDEO_PENALTY (0.05)
//!   Video deepfakes are more sophisticated and harder to detect reliably.
//!   A 5 % penalty reflects the elevated false-negative risk for video content.
//!
//! AUDIO_PENALTY (0.03)
//!   Audio cloning is somewhat less visually convincing but still risky.
//!   A 3 % penalty reflects that current PRISM text/image heuristics are
//!   less reliable when applied to audio transcripts.

fn parse_env_f64(key: &str, default: f64) -> f64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 0.0)
        .unwrap_or(default)
}

/// Immutable weight configuration.  Created once at startup and shared via
/// Axum `State`.  All fields are `f64` (Copy), so State cloning is cheap.
#[derive(Debug, Clone, Copy)]
pub struct Weights {
    /// Multiplier applied to `(1.0 - prism_score)`.
    pub prism_weight: f64,
    /// Additive bonus when AIP identity verification succeeds.
    pub identity_bonus: f64,
    /// Subtractive penalty for video content.
    pub video_penalty: f64,
    /// Subtractive penalty for audio content.
    pub audio_penalty: f64,
}

impl Weights {
    pub fn from_env() -> Self {
        let w = Weights {
            prism_weight: parse_env_f64("PRISM_WEIGHT", 0.70),
            identity_bonus: parse_env_f64("IDENTITY_BONUS", 0.15),
            video_penalty: parse_env_f64("VIDEO_PENALTY", 0.05),
            audio_penalty: parse_env_f64("AUDIO_PENALTY", 0.03),
        };
        tracing::info!(
            prism_weight = w.prism_weight,
            identity_bonus = w.identity_bonus,
            video_penalty = w.video_penalty,
            audio_penalty = w.audio_penalty,
            "CCVL weights loaded"
        );
        w
    }
}
