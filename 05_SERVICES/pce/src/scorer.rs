//! Provenance score aggregation.
//!
//! Combines six independent provenance signals into a single score ∈ [0.0, 1.0].
//!
//! ## Design principles
//!
//!   Absence of a signal ≠ negative signal.
//!   When a submodule result is None (no data provided), it contributes zero
//!   to the score.  This ensures scorer_neutral_no_metadata == 0.50 exactly.
//!
//!   Hard overrides for physically impossible or cryptographically proven states:
//!     C2PA ai_generation_present → score.min(0.18)  (content admits being AI)
//!     edit_before_capture anomaly → score.min(0.12)  (physically impossible)
//!
//! ## Formula
//!
//!   Base: 0.5 (neutral — no information)
//!
//!   SVE  (signature):
//!     valid   → +0.20  (cryptographic proof of origin)
//!     invalid → -0.08  (signed but broken — suspicious)
//!     absent  →  0.00  (common; not evidence of forgery)
//!
//!   C2PA (manifest):
//!     ai_generation_present → return score.min(0.18)  [HARD OVERRIDE]
//!     valid (no AI)   → +0.22  (full provenance chain verified)
//!     invalid         → -0.10  (manifest present but broken)
//!     valid = None    → -0.04  (manifest present but structurally null)
//!
//!   WDE  (watermark):
//!     detected → -(0.28 × confidence)
//!
//!   TCE  (temporal consistency):
//!     edit_before_capture anomaly → return score.min(0.12)  [HARD OVERRIDE]
//!     consistent   → +0.10
//!     inconsistent → -0.22
//!     null         →  0.00
//!
//!   SrVE (source trust, ∈ [0,1]):
//!     Contribution = (trust - 0.5) × 0.22
//!
//!   CHA  (hash anchored):
//!     seen_before → +0.04  (content has a traceable history)
//!
//! Final score is clamped to [0.0, 1.0].
//!
//! PATENT NOTE (PCE-NM-7): Weighted provenance score aggregation function
//! combining cryptographic, statistical, reputational, and temporal signals
//! with hard override rules for physically impossible states.  The specific
//! weight assignments and the "hard override" pattern are the novel design.
//! No prior system combines all six signal types with hard overrides in a
//! single calibrated provenance score.

use crate::submodules::{C2paResult, ChaResult, SrveResult, SveResult, TceResult, WdeResult};

/// Compute the aggregate provenance score from all six submodule results.
///
/// All parameters are `Option<&T>`.  Passing `None` means "no data available"
/// and contributes zero to the score.  This is the correct behaviour for
/// content submitted without provenance metadata.
pub fn compute(
    sve: Option<&SveResult>,
    c2pa: Option<&C2paResult>,
    cha: Option<&ChaResult>,
    wde: Option<&WdeResult>,
    srve: Option<&SrveResult>,
    tce: Option<&TceResult>,
) -> f64 {
    // Start at 0.5: neutral when no information available.
    // TEST 10 depends on this: all-None → exactly 0.50.
    let mut score = 0.50_f64;

    // ── SVE: cryptographic signature ──────────────────────────────────────────
    // Weight: +0.20 valid, -0.08 invalid, 0.00 absent
    if let Some(r) = sve {
        match r.valid {
            Some(true) => score += 0.20,
            Some(false) => score -= 0.08,
            None => {}
        }
    }

    // ── C2PA: provenance chain ────────────────────────────────────────────────
    // HARD OVERRIDE: ai_generation_present caps score at 0.18.
    // The content itself admits to being AI-generated.  No other signal
    // can overcome this admission.
    if let Some(r) = c2pa {
        if r.ai_generation_present {
            // PATENT NOTE: Hard override for C2PA ai_generation admission.
            // This is the "content confesses" signal — irreversible.
            return score.min(0.18);
        }
        match r.valid {
            Some(true) => score += 0.22,
            Some(false) => score -= 0.10,
            None => score -= 0.04, // manifest provided but structurally null
        }
    }

    // ── WDE: statistical watermark ────────────────────────────────────────────
    // Weight: up to -0.28 (scaled by confidence)
    if let Some(r) = wde {
        if r.detected {
            score -= 0.28 * r.confidence;
        }
    }

    // ── TCE: temporal consistency ─────────────────────────────────────────────
    // HARD OVERRIDE: edit_before_capture is a physical impossibility.
    // Content cannot be edited before it was captured — metadata fabrication.
    if let Some(r) = tce {
        if r.anomalies
            .iter()
            .any(|a| a.starts_with("edit_before_capture"))
        {
            // PATENT NOTE (PCE-NM-6): edit_before_capture hard override.
            // Physically impossible event sequence → near-certain fabrication.
            return score.min(0.12);
        }
        match r.consistent {
            Some(true) => score += 0.10,
            Some(false) => score -= 0.22,
            None => {}
        }
    }

    // ── SrVE: source reputation ───────────────────────────────────────────────
    // A prior, not a verdict.  trust=1.0 → +0.11, trust=0.5 → 0.00, trust=0.0 → -0.11
    if let Some(r) = srve {
        if let Some(trust) = r.trust {
            score += (trust - 0.5) * 0.22;
        }
    }

    // ── CHA: historical consistency ───────────────────────────────────────────
    // Weak positive: the content has a traceable past in the audit chain.
    if let Some(r) = cha {
        if r.seen_before {
            score += 0.04;
        }
    }

    score.clamp(0.0, 1.0)
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn sve_valid() -> SveResult {
        SveResult {
            valid: Some(true),
            signer_id: None,
            error: None,
        }
    }
    fn sve_invalid() -> SveResult {
        SveResult {
            valid: Some(false),
            signer_id: None,
            error: Some("bad".into()),
        }
    }

    fn c2pa_valid_no_ai() -> C2paResult {
        C2paResult {
            valid: Some(true),
            ai_generation_present: false,
            ..Default::default()
        }
    }
    fn c2pa_ai_gen() -> C2paResult {
        C2paResult {
            valid: Some(true),
            ai_generation_present: true,
            ..Default::default()
        }
    }
    fn c2pa_absent_manifest() -> C2paResult {
        // Manifest provided but structurally null — valid = None
        C2paResult {
            valid: None,
            ai_generation_present: false,
            ..Default::default()
        }
    }

    fn cha_seen() -> ChaResult {
        ChaResult {
            seen_before: true,
            previous: None,
        }
    }
    fn cha_unseen() -> ChaResult {
        ChaResult {
            seen_before: false,
            previous: None,
        }
    }

    fn wde_none() -> WdeResult {
        WdeResult::default()
    }

    fn srve_high() -> SrveResult {
        SrveResult {
            trust: Some(0.92),
            verified: Some(true),
            tier: Some("high".into()),
            error: None,
        }
    }
    fn srve_low() -> SrveResult {
        SrveResult {
            trust: Some(0.10),
            verified: Some(false),
            tier: Some("low".into()),
            error: None,
        }
    }

    fn tce_ok() -> TceResult {
        TceResult {
            consistent: Some(true),
            anomalies: vec![],
            error: None,
        }
    }
    fn tce_fail() -> TceResult {
        TceResult {
            consistent: Some(false),
            anomalies: vec!["edit_before_capture: action 'edit' precedes capture".into()],
            error: None,
        }
    }

    // TEST 9: scorer_high_provenance
    #[test]
    fn test_scorer_high_provenance() {
        let score = compute(
            Some(&sve_valid()),
            Some(&c2pa_valid_no_ai()),
            Some(&cha_unseen()),
            Some(&wde_none()),
            Some(&srve_high()),
            Some(&tce_ok()),
        );
        // 0.50 + 0.20(SVE) + 0.22(C2PA) + 0.10(TCE) + (0.92-0.5)*0.22(SrVE)
        // = 0.50 + 0.20 + 0.22 + 0.10 + 0.0924 = 1.1124 → clamped to 1.0
        assert!(
            score > 0.80,
            "all positive signals must yield provenance_score > 0.80, got {score:.4}"
        );
    }

    // TEST 10: scorer_neutral_no_metadata
    // All None → base score = 0.50 exactly
    #[test]
    fn test_scorer_neutral_no_metadata() {
        let score = compute(None, None, None, None, None, None);
        assert!(
            (score - 0.50).abs() < 1e-10,
            "absence of all signals must yield exactly 0.50, got {score:.6}"
        );
    }

    // Low provenance: invalid signature, absent C2PA, low source, temporal fail
    #[test]
    fn test_scorer_low_provenance() {
        let score = compute(
            Some(&sve_invalid()),
            Some(&c2pa_absent_manifest()),
            Some(&cha_unseen()),
            Some(&wde_none()),
            Some(&srve_low()),
            Some(&tce_fail()),
        );
        // tce_fail has edit_before_capture → hard override → score.min(0.12)
        // score before TCE: 0.50 - 0.08(SVE) - 0.04(C2PA) + (0.10-0.5)*0.22(SrVE)
        // = 0.50 - 0.08 - 0.04 - 0.088 = 0.292 → tce override → min(0.12) = 0.12
        assert!(
            score < 0.25,
            "all negative signals must yield provenance_score < 0.25, got {score:.4}"
        );
    }

    // C2PA ai_generation hard override
    #[test]
    fn test_scorer_ai_generation_override() {
        let score = compute(
            Some(&sve_valid()),   // +0.20 → 0.70
            Some(&c2pa_ai_gen()), // ai_generation → return 0.70.min(0.18) = 0.18
            Some(&cha_unseen()),
            Some(&wde_none()),
            Some(&srve_high()),
            Some(&tce_ok()),
        );
        assert!(
            score < 0.20,
            "C2PA ai_generation hard override must cap score < 0.20, got {score:.4}"
        );
    }

    // edit_before_capture hard override
    #[test]
    fn test_scorer_edit_before_capture_override() {
        let score = compute(
            None,
            None,
            None,
            None,
            None,
            Some(&tce_fail()), // edit_before_capture → score.min(0.12)
        );
        assert!(
            score < 0.15,
            "edit_before_capture must cap score < 0.15, got {score:.4}"
        );
    }

    // Watermark reduces score
    #[test]
    fn test_scorer_watermark_reduces_score() {
        let wde_watermarked = WdeResult {
            detected: true,
            watermark_type: Some("llm_statistical".into()),
            confidence: 1.0,
            z_score: Some(8.0),
            error: None,
        };
        let baseline = compute(None, None, None, None, None, None);
        let watermarked = compute(None, None, None, Some(&wde_watermarked), None, None);
        assert!(
            watermarked < baseline,
            "watermark must reduce score below baseline {baseline:.4}, got {watermarked:.4}"
        );
    }

    // Score is always clamped
    #[test]
    fn test_scorer_always_clamped() {
        let max_score = compute(
            Some(&sve_valid()),
            Some(&c2pa_valid_no_ai()),
            Some(&cha_seen()),
            Some(&wde_none()),
            Some(&SrveResult {
                trust: Some(1.0),
                verified: Some(true),
                tier: Some("high".into()),
                error: None,
            }),
            Some(&tce_ok()),
        );
        assert!(
            max_score <= 1.0,
            "score must not exceed 1.0, got {max_score}"
        );

        let min_score = compute(
            Some(&sve_invalid()),
            Some(&c2pa_ai_gen()),
            Some(&cha_unseen()),
            Some(&WdeResult {
                detected: true,
                watermark_type: Some("llm_statistical".into()),
                confidence: 1.0,
                z_score: Some(9.0),
                error: None,
            }),
            Some(&srve_low()),
            Some(&tce_fail()),
        );
        assert!(
            min_score >= 0.0,
            "score must not go below 0.0, got {min_score}"
        );
    }
}
