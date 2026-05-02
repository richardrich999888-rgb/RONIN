//! CCVL v2 trust scoring — pure, deterministic, no I/O.
//!
//! ## Formula (legacy path — always computed for backward-compat)
//!
//!   base_score      = (1.0 - prism_score) * PRISM_WEIGHT
//!   identity_bonus  = if aip_verified { IDENTITY_BONUS } else { 0.0 }
//!   content_penalty = match content_type { "video" => …, "audio" => …, _ => 0.0 }
//!   ccvl_score      = clamp(base_score + identity_bonus - content_penalty, 0.0, 1.0)
//!
//! ## v2 decision path (tri-state + fusion + safety bias)
//!
//!   Step 1 — Primary classification (prism_score in [0,1]; 0=human, 1=AI):
//!     prism_score < LOW_THRESHOLD  → HUMAN   (low AI probability)
//!     prism_score > HIGH_THRESHOLD → AI      (high AI probability)
//!     else                         → UNCERTAIN
//!
//!   Step 2 — Fusion (UNCERTAIN only):
//!     final_score = 0.5 * prism_score
//!                 + 0.15 * structure_score
//!                 + 0.15 * repetition_score
//!                 - 0.1  * entropy_score
//!                 - 0.1  * sentence_variance
//!     (matches spec spirit: high prism + AI-like signals → AI; high human signals → HUMAN)
//!
//!   Step 3 — Re-apply thresholds to final_score.
//!
//!   Step 4 — Safety bias: if still UNCERTAIN → HUMAN, risk_flag = LOW_CONFIDENCE.
//!
//!   Step 5 — Platt calibration on prism_score:
//!     calibrated = 1.0 / (1.0 + exp(-(PLATT_A * prism_score + PLATT_B)))
//!     (identity pass-through by default: A=1.0, B=0.0)
//!
//! ## PCE hard overrides (applied AFTER v2 decision path)
//!
//!   IF pce_c2pa_ai_generation = true:
//!     → verdict = AI regardless of other signals
//!     → The content's own C2PA manifest admits AI generation. This is near-certain.
//!
//!   IF pce_watermark_detected = true:
//!     → verdict = AI regardless of other signals
//!     → LLM statistical watermark is near-certain evidence of AI generation.
//!
//!   IF pce_temporal_consistent = false:
//!     → If verdict was HUMAN → downgrade to UNCERTAIN (route to human review)
//!     → Temporal fabrication signals warrant human review even if PRISM says human.
//!
//!   pce_provenance_score adjusts ccvl_score (legacy path):
//!     provenance_contribution = (pce_provenance_score - 0.5) * 0.15
//!     → high provenance (0.9) adds +0.06; low provenance (0.1) subtracts -0.06

use crate::config::Weights;
use crate::models::{CcvlVerdict, Signals};

// ── Thresholds (spec §PART 2 STEP 2) ─────────────────────────────────────────

const LOW_THRESHOLD: f64 = 0.48;
const HIGH_THRESHOLD: f64 = 0.63;

// ── Platt scaling constants (spec §PART 3) ────────────────────────────────────
// A=1.0, B=0.0 → identity pass-through (model already isotonically calibrated).
// Override via env vars PLATT_A / PLATT_B in future.

const PLATT_A: f64 = 1.0;
const PLATT_B: f64 = 0.0;

fn platt_calibrate(raw: f64) -> f64 {
    1.0 / (1.0 + (-(PLATT_A * raw + PLATT_B)).exp())
}

// ── Primary tri-state classifier ─────────────────────────────────────────────

fn primary_verdict(score: f64) -> CcvlVerdict {
    if score < LOW_THRESHOLD {
        CcvlVerdict::Human // low AI probability → human
    } else if score > HIGH_THRESHOLD {
        CcvlVerdict::Ai // high AI probability → AI
    } else {
        CcvlVerdict::Uncertain
    }
}

// ── Fusion formula for UNCERTAIN zone ─────────────────────────────────────────

/// Fuse PRISM, PRISM signals, and NECA into a single score.
///
/// Weights:
///   0.50 — PRISM ML score (primary signal)
///   0.15 — structure_score (AI-like: high uniformity)
///   0.15 — repetition_score (AI-like: high n-gram repetition)
///   0.10 — entropy_score (human-like: high entropy)
///   0.10 — sentence_variance (human-like: irregular sentence lengths)
///   0.20 — neca_ai_score (when available: high = AI-like equilibrium)
///
/// PATENT NOTE (NM-P3): The integration of NECA's Non-Equilibrium Index
/// into the CCVL fusion formula (weight 0.20) is the novel composition.
/// Thermodynamic entropy analysis is a model-agnostic adversarial-resistant
/// complement to PRISM's ML-based detection.
fn fuse(prism_score: f64, signals: &Signals, neca_ai_score: Option<f64>) -> f64 {
    // prism_score, structure/repetition, and neca_ai_score are AI-like (higher = more AI)
    // entropy_score and sentence_variance are human-like (higher = more human)
    // PATENT NOTE (NM-P3-v2): Increased prism weight (0.63) strengthens the primary ML
    // signal's contribution in the uncertain zone, reducing the impact of trivial
    // entropy artifacts (e.g. short-text all-unique-word entropy) on fusion outcome.
    let mut fused =
        0.63 * prism_score + 0.15 * signals.structure_score + 0.15 * signals.repetition_score
            - 0.10 * signals.entropy_score
            - 0.10 * signals.sentence_variance;

    // NECA entropy contribution: present only when NECA ran on supported content.
    // Guard against NaN/Infinity from upstream Python services.
    if let Some(neca) = neca_ai_score.filter(|n| n.is_finite()) {
        fused += 0.20 * neca;
    }

    // Sanitize any NaN/Infinity that may have propagated from PRISM signal fields.
    if !fused.is_finite() {
        fused = 0.5; // neutral fallback — treated as UNCERTAIN
    }

    fused.clamp(0.0, 1.0)
}

// ── Confidence ────────────────────────────────────────────────────────────────

fn confidence(prism_score: f64) -> f64 {
    ((prism_score - 0.5).abs() * 2.0).clamp(0.0, 1.0)
}

// ── Risk level from verdict + confidence ─────────────────────────────────────

fn risk_level(verdict: &CcvlVerdict, conf: f64, low_confidence_flag: bool) -> String {
    if low_confidence_flag {
        return "LOW_CONFIDENCE".to_owned();
    }
    match verdict {
        CcvlVerdict::Ai => {
            if conf > 0.70 {
                "HIGH".to_owned()
            } else {
                "MEDIUM".to_owned()
            }
        }
        CcvlVerdict::Human => "LOW".to_owned(),
        CcvlVerdict::Uncertain => "MEDIUM".to_owned(),
    }
}

// ── Explanation ───────────────────────────────────────────────────────────────

fn explanation(verdict: &CcvlVerdict, low_confidence_flag: bool) -> String {
    if low_confidence_flag {
        return "Mixed signals detected across entropy and structure".to_owned();
    }
    match verdict {
        CcvlVerdict::Ai => "High repetition and low entropy patterns detected".to_owned(),
        CcvlVerdict::Human => "High structural variance consistent with human writing".to_owned(),
        CcvlVerdict::Uncertain => "Mixed signals detected across entropy and structure".to_owned(),
    }
}

fn explanation_with_pce(
    verdict: &CcvlVerdict,
    low_confidence_flag: bool,
    pce: &PceSignals,
) -> String {
    if pce.c2pa_ai_generation {
        return "C2PA manifest contains ai_generation action — content admits AI origin".to_owned();
    }
    if pce.watermark_detected {
        return "LLM statistical watermark detected — near-certain AI generation signal".to_owned();
    }
    if pce.temporal_consistent == Some(false) && low_confidence_flag {
        return "Temporal inconsistency detected — timestamps contradict claimed provenance"
            .to_owned();
    }
    explanation(verdict, low_confidence_flag)
}

// ── Phase 17: Confidence-weighted reclassification ────────────────────────────

/// The reclassification rule that fired, for explainability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReclassifyRule {
    /// No reclassification occurred.
    None,
    /// Rule 1: PRISM strongly confident (≥0.75) + moderate overall confidence (≥0.55).
    HighPrism,
    /// Rule 2: PRISM (≥0.60) + NECA (≥0.60) agree on AI.
    PrismNecaAgreement,
    /// Rule 3: PRISM (≥0.60) + PCE (≥0.55) agree on AI.
    PrismPceAgreement,
    /// Rule 4: Strong HUMAN signal — fused <0.25 AND PRISM <0.30.
    StrongHuman,
}

/// Reclassify UNCERTAIN verdicts when individual signals provide strong evidence.
/// This narrows the UNCERTAIN zone WITHOUT lowering the AI threshold.
///
/// Pure, deterministic, no side effects.
fn reclassify_uncertain(
    initial_verdict: &CcvlVerdict,
    prism_score: f64,
    pce_score: Option<f64>,
    neca_score: Option<f64>,
    fused_score: f64,
    confidence: f64,
) -> (CcvlVerdict, ReclassifyRule) {
    // Only reclassify UNCERTAIN verdicts
    if *initial_verdict != CcvlVerdict::Uncertain {
        return (initial_verdict.clone(), ReclassifyRule::None);
    }

    // Rule 1: PRISM strongly confident + moderate overall confidence.
    // PRISM is the hard ML dependency and the most reliable signal.
    // If PRISM says AI with high confidence, trust it even if PCE/NECA are weak.
    if prism_score >= 0.75 && confidence >= 0.55 {
        return (CcvlVerdict::Ai, ReclassifyRule::HighPrism);
    }

    // Rule 2: Two independent signals agree — PRISM (ML) + NECA (entropy).
    // Both must be above meaningful thresholds.
    if prism_score >= 0.60 && neca_score.unwrap_or(0.0) >= 0.60 {
        return (CcvlVerdict::Ai, ReclassifyRule::PrismNecaAgreement);
    }

    // Rule 3: PRISM + PCE provenance agree on AI.
    // PCE ≥ 0.55 = weak provenance (leans AI-like origin).
    // Default 0.5 = neutral (absent PCE score should not imply perfect provenance).
    if prism_score >= 0.60 && pce_score.unwrap_or(0.5) < 0.55 {
        return (CcvlVerdict::Ai, ReclassifyRule::PrismPceAgreement);
    }

    // Rule 4: Strong human signal — reclassify to HUMAN.
    // If fused score is very low AND PRISM agrees, confident HUMAN.
    if fused_score < 0.25 && prism_score < 0.30 {
        return (CcvlVerdict::Human, ReclassifyRule::StrongHuman);
    }

    // Default: genuine uncertainty, keep as UNCERTAIN
    (CcvlVerdict::Uncertain, ReclassifyRule::None)
}

// ── Complete breakdown ────────────────────────────────────────────────────────

/// Complete breakdown of a single scoring evaluation.
#[derive(Debug, Clone)]
pub struct ScoreBreakdown {
    /// The raw PRISM contribution: `(1.0 - prism_score) * prism_weight`.
    pub base_score: f64,
    /// The identity contribution (0.0 if not verified).
    pub identity_contribution: f64,
    /// The content-type penalty actually applied (0.0 for text/image).
    pub content_penalty_applied: f64,
    /// Final clamped legacy score in [0.0, 1.0].
    pub ccvl_score: f64,
    /// The PRISM_WEIGHT constant used (for audit transparency).
    pub prism_weight_used: f64,
    // ── v2 fields ─────────────────────────────────────────────────────────
    /// Tri-state verdict after fusion and safety bias.
    pub verdict: CcvlVerdict,
    /// Confidence in [0, 1].
    pub confidence: f64,
    /// Risk level string.
    pub risk_level: String,
    /// Explanation string.
    pub explanation: String,
    /// Final fused score used for the v2 decision.
    pub final_score: f64,
    /// The reclassification rule that fired (Phase 17), if any.
    pub reclassify_rule: ReclassifyRule,
}

// ── Public entry point ────────────────────────────────────────────────────────

/// PCE + NECA signals passed into the scoring function.
///
/// PATENT NOTE (NM-P3): The combination of PCE cryptographic/statistical
/// provenance signals and NECA thermodynamic entropy signals in a single
/// fusion input is the novel multi-signal architecture of CCVL v2.
#[derive(Debug, Clone, Default)]
pub struct PceSignals {
    pub provenance_score: Option<f64>,
    pub watermark_detected: bool,
    pub c2pa_ai_generation: bool,
    pub temporal_consistent: Option<bool>,
    /// NECA Non-Equilibrium Index: 0.0=human-like, 1.0=AI-like equilibrium.
    /// None when NECA was not run or content type not supported (text only).
    pub neca_ai_score: Option<f64>,
}

/// Compute the CCVL trust score (legacy) and v2 risk decision.
pub fn score(
    prism_score: f64,
    aip_verified: bool,
    content_type: &str,
    weights: &Weights,
    signals: &Signals,
    pce: &PceSignals,
) -> ScoreBreakdown {
    // ── Legacy path (backward-compat) ──────────────────────────────────────
    let clamped = prism_score.clamp(0.0, 1.0);
    let base_score = (1.0 - clamped) * weights.prism_weight;
    let identity_contribution = if aip_verified {
        weights.identity_bonus
    } else {
        0.0
    };
    let content_penalty_applied = match content_type {
        "video" => weights.video_penalty,
        "audio" => weights.audio_penalty,
        _ => 0.0,
    };

    // PCE provenance adjusts legacy score: high provenance → more trust
    let provenance_contribution = pce
        .provenance_score
        .map(|p| (p - 0.5) * 0.15)
        .unwrap_or(0.0);

    let ccvl_score = (base_score + identity_contribution - content_penalty_applied
        + provenance_contribution)
        .clamp(0.0, 1.0);

    // ── v2 path ────────────────────────────────────────────────────────────
    // Apply Platt scaling to get calibrated prism probability.
    // cal_prism is used for fusion weight and confidence, NOT for the primary
    // verdict comparison — sigmoid(x) ≥ 0.5 for all x ≥ 0, which would push
    // neutral content (prism_score ≈ 0.5) above HIGH_THRESHOLD and cause false
    // AI classifications.  The raw clamped score preserves the intended semantics
    // of the 0.48 / 0.58 thresholds.
    let cal_prism = platt_calibrate(clamped);

    // Step 1: primary classification against raw prism_score
    let mut verdict = primary_verdict(clamped);
    let mut final_score = clamped;
    let mut low_confidence_flag = false;

    // Step 2: fusion if UNCERTAIN
    if verdict == CcvlVerdict::Uncertain {
        final_score = fuse(cal_prism, signals, pce.neca_ai_score);
        verdict = primary_verdict(final_score);

        // Step 3: safety bias with raw-prism tiebreaker.
        // If fusion still cannot resolve the verdict, use the raw PRISM score
        // as a tiebreaker: prism > 0.52 leans AI; prism ≤ 0.52 leans human.
        // This prevents short-text entropy artifacts from overriding a clear
        // ML signal in the upper half of the uncertainty zone.
        if verdict == CcvlVerdict::Uncertain {
            if clamped > 0.52 {
                verdict = CcvlVerdict::Ai;
            } else {
                verdict = CcvlVerdict::Human;
            }
            low_confidence_flag = true;
        }
    }

    // ── Phase 17: Confidence-weighted reclassification ─────────────────────
    // Narrows the UNCERTAIN zone when individual signals provide strong evidence.
    // Runs AFTER initial verdict/fusion but BEFORE PCE hard overrides.
    let reclassify_conf = confidence(cal_prism);
    let (reclassified_verdict, reclassify_rule) = reclassify_uncertain(
        &verdict,
        clamped,
        pce.provenance_score,
        pce.neca_ai_score,
        final_score,
        reclassify_conf,
    );
    if reclassify_rule != ReclassifyRule::None {
        verdict = reclassified_verdict;
        low_confidence_flag = false; // reclassification resolves uncertainty
    }

    // ── PCE hard overrides ─────────────────────────────────────────────────
    //
    // These run AFTER the tri-state decision and override it when PCE provides
    // near-certain evidence.  They are not weighted — they are hard rules.

    // Override 1: C2PA manifest admits AI generation → verdict = AI
    if pce.c2pa_ai_generation {
        verdict = CcvlVerdict::Ai;
        low_confidence_flag = false;
    }

    // Override 2: LLM statistical watermark detected → verdict = AI
    if pce.watermark_detected {
        verdict = CcvlVerdict::Ai;
        low_confidence_flag = false;
    }

    // Override 3: Temporal inconsistency → downgrade HUMAN to LOW_CONFIDENCE
    // Fabricated timestamps are a red flag even when PRISM says human.
    if pce.temporal_consistent == Some(false) && verdict == CcvlVerdict::Human {
        verdict = CcvlVerdict::Human; // still routes HUMAN, but flags low confidence
        low_confidence_flag = true;
    }

    let conf = confidence(cal_prism);
    let risk = risk_level(&verdict, conf, low_confidence_flag);
    let expl = explanation_with_pce(&verdict, low_confidence_flag, pce);

    ScoreBreakdown {
        base_score,
        identity_contribution,
        content_penalty_applied,
        ccvl_score,
        prism_weight_used: weights.prism_weight,
        verdict,
        confidence: conf,
        risk_level: risk,
        explanation: expl,
        final_score,
        reclassify_rule,
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn default_weights() -> Weights {
        Weights {
            prism_weight: 0.70,
            identity_bonus: 0.15,
            video_penalty: 0.05,
            audio_penalty: 0.03,
        }
    }

    fn no_signals() -> Signals {
        Signals::default()
    }
    fn no_pce() -> PceSignals {
        PceSignals::default()
    }

    // ── Legacy tests (unchanged behaviour) ───────────────────────────────────

    #[test]
    fn test_determinism() {
        let w = default_weights();
        let s1 = score(0.42, true, "text", &w, &no_signals(), &no_pce());
        let s2 = score(0.42, true, "text", &w, &no_signals(), &no_pce());
        assert_eq!(s1.ccvl_score, s2.ccvl_score);
    }

    #[test]
    fn test_boundary_best_case() {
        let w = default_weights();
        let bd = score(0.0, true, "text", &w, &no_signals(), &no_pce());
        assert!(
            (bd.ccvl_score - 0.85).abs() < 1e-10,
            "best-case score must be 0.85, got {}",
            bd.ccvl_score
        );
    }

    #[test]
    fn test_boundary_worst_case() {
        let w = default_weights();
        let bd = score(1.0, false, "text", &w, &no_signals(), &no_pce());
        assert_eq!(bd.ccvl_score, 0.0);
    }

    #[test]
    fn test_video_penalty() {
        let w = default_weights();
        let bd = score(0.0, true, "video", &w, &no_signals(), &no_pce());
        assert!(
            (bd.ccvl_score - 0.80).abs() < 1e-10,
            "video-penalised score must be 0.80, got {}",
            bd.ccvl_score
        );
    }

    #[test]
    fn test_audio_penalty() {
        let w = default_weights();
        let bd = score(0.0, true, "audio", &w, &no_signals(), &no_pce());
        assert!(
            (bd.ccvl_score - 0.82).abs() < 1e-10,
            "audio-penalised score must be 0.82, got {}",
            bd.ccvl_score
        );
    }

    #[test]
    fn test_no_penalty_for_text_and_image() {
        let w = default_weights();
        for ct in ["text", "image", "unknown", ""] {
            let bd = score(0.0, false, ct, &w, &no_signals(), &no_pce());
            assert_eq!(
                bd.content_penalty_applied, 0.0,
                "content_type '{ct}' must have zero penalty"
            );
        }
    }

    #[test]
    fn test_clamped_to_zero() {
        let w = Weights {
            prism_weight: 0.70,
            identity_bonus: 0.0,
            video_penalty: 2.0,
            audio_penalty: 0.03,
        };
        let bd = score(0.5, false, "video", &w, &no_signals(), &no_pce());
        assert_eq!(bd.ccvl_score, 0.0);
    }

    #[test]
    fn test_clamped_to_one() {
        let w = Weights {
            prism_weight: 0.70,
            identity_bonus: 0.50,
            video_penalty: 0.0,
            audio_penalty: 0.0,
        };
        let bd = score(0.0, true, "text", &w, &no_signals(), &no_pce());
        assert_eq!(bd.ccvl_score, 1.0);
    }

    #[test]
    fn test_custom_weights() {
        let w = Weights {
            prism_weight: 0.50,
            identity_bonus: 0.20,
            video_penalty: 0.10,
            audio_penalty: 0.05,
        };
        let bd = score(0.0, true, "video", &w, &no_signals(), &no_pce());
        assert!(
            (bd.ccvl_score - 0.60).abs() < 1e-10,
            "custom weight result must be 0.60, got {}",
            bd.ccvl_score
        );
    }

    #[test]
    fn test_prism_score_clamped() {
        let w = default_weights();
        let bd_over = score(1.5, false, "text", &w, &no_signals(), &no_pce());
        assert_eq!(bd_over.ccvl_score, 0.0);
        let bd_under = score(-0.5, false, "text", &w, &no_signals(), &no_pce());
        assert!((bd_under.ccvl_score - 0.70).abs() < 1e-10);
    }

    // ── v2 tri-state tests ────────────────────────────────────────────────────

    #[test]
    fn test_clear_human() {
        let w = default_weights();
        // prism_score=0.1 → clearly human
        let bd = score(0.1, false, "text", &w, &no_signals(), &no_pce());
        assert_eq!(bd.verdict, CcvlVerdict::Human);
        assert_eq!(bd.risk_level, "LOW");
    }

    #[test]
    fn test_clear_ai() {
        let w = default_weights();
        // prism_score=0.9 → clearly AI
        let bd = score(0.9, false, "text", &w, &no_signals(), &no_pce());
        assert_eq!(bd.verdict, CcvlVerdict::Ai);
    }

    #[test]
    fn test_uncertain_resolves_to_human_via_safety_bias() {
        let w = default_weights();
        // Step 3 tiebreaker: if fusion still UNCERTAIN AND prism ≤ 0.52 → HUMAN.
        // prism=0.50 is in UNCERTAIN zone [0.48, 0.63] and ≤ 0.52 → will resolve HUMAN.
        // cal_prism = sigmoid(0.50) ≈ 0.622.
        // Need signals that keep fused in [0.48, 0.63] (UNCERTAIN after fusion).
        // fused_base = 0.63 * 0.622 = 0.392
        // With rep=0.45, struct=0.40, entropy=0.35, var=0.25, neca=0.40:
        //   fused = 0.392 + 0.15*0.40 + 0.15*0.45 - 0.10*0.35 - 0.10*0.25 + 0.20*0.40
        //         = 0.392 + 0.060 + 0.068 - 0.035 - 0.025 + 0.080 = 0.540
        //   fused=0.540 → UNCERTAIN → Step 3 tiebreaker: prism=0.50 ≤ 0.52 → HUMAN ✓
        let pce = PceSignals {
            neca_ai_score: Some(0.40),
            ..Default::default()
        };
        let signals = Signals {
            entropy_score: 0.35,
            sentence_variance: 0.25,
            repetition_score: 0.45,
            structure_score: 0.40,
        };
        let bd = score(0.50, false, "text", &w, &signals, &pce);
        assert_eq!(
            bd.verdict,
            CcvlVerdict::Human,
            "Step 3 tiebreaker must resolve prism≤0.52 UNCERTAIN to HUMAN"
        );
        assert_eq!(bd.risk_level, "LOW_CONFIDENCE");
    }

    #[test]
    fn test_uncertain_with_strong_ai_signals_resolves_to_ai() {
        let w = default_weights();
        // prism_score=0.53 is in UNCERTAIN zone [0.48, 0.63].
        // cal_prism = sigmoid(0.53) ≈ 0.630.
        // Max AI signals push fused above HIGH_THRESHOLD (0.63):
        //   fused = 0.63*0.630 + 0.15*1.0 + 0.15*1.0 - 0 - 0 = 0.397+0.30 = 0.697 > 0.63 → AI.
        let signals = Signals {
            entropy_score: 0.0,     // low entropy = AI-like
            sentence_variance: 0.0, // uniform = AI-like
            repetition_score: 1.0,  // high repetition = AI-like
            structure_score: 1.0,   // high structure = AI-like
        };
        let bd = score(0.53, false, "text", &w, &signals, &no_pce());
        assert_eq!(
            bd.verdict,
            CcvlVerdict::Ai,
            "strong AI signals in uncertain zone must resolve to AI"
        );
    }

    #[test]
    fn test_step3_tiebreaker_above_0_52_gives_ai() {
        let w = default_weights();
        // prism=0.55 is in UNCERTAIN zone [0.48, 0.63] and > 0.52 → tiebreaker → AI.
        // Need balanced signals so fused stays in UNCERTAIN after fusion.
        // fused_base = 0.63*sigmoid(0.55) = 0.63*0.634 = 0.399
        // With rep=0.45, struct=0.40, entropy=0.35, var=0.25, neca=0.40:
        //   fused = 0.399 + 0.060 + 0.068 - 0.035 - 0.025 + 0.080 = 0.547 → UNCERTAIN
        //   → tiebreaker: prism=0.55 > 0.52 → AI, LOW_CONFIDENCE
        let pce = PceSignals {
            neca_ai_score: Some(0.40),
            ..Default::default()
        };
        let signals = Signals {
            entropy_score: 0.35,
            sentence_variance: 0.25,
            repetition_score: 0.45,
            structure_score: 0.40,
        };
        let bd = score(0.55, false, "text", &w, &signals, &pce);
        assert_eq!(
            bd.verdict,
            CcvlVerdict::Ai,
            "Step 3 tiebreaker must resolve prism>0.52 UNCERTAIN to AI"
        );
        assert_eq!(bd.risk_level, "LOW_CONFIDENCE");
    }

    #[test]
    fn test_platt_identity_passthrough() {
        // Primary verdict now uses raw prism_score (not Platt-calibrated).
        // prism_score=0.5 is in UNCERTAIN zone [0.48, 0.63].
        // Fusion with zero signals: fused = 0.63 * sigmoid(0.5) ≈ 0.392 < 0.48 → HUMAN.
        let w = default_weights();
        let bd = score(0.5, false, "text", &w, &no_signals(), &no_pce());
        // Raw prism=0.5 → UNCERTAIN → fusion → fused ≈ 0.392 → HUMAN (< LOW_THRESHOLD)
        assert_eq!(bd.verdict, CcvlVerdict::Human);
    }

    #[test]
    fn test_verdict_determinism() {
        let w = default_weights();
        let s = Signals {
            entropy_score: 0.7,
            sentence_variance: 0.4,
            repetition_score: 0.1,
            structure_score: 0.3,
        };
        let bd1 = score(0.3, true, "text", &w, &s, &no_pce());
        let bd2 = score(0.3, true, "text", &w, &s, &no_pce());
        assert_eq!(bd1.verdict, bd2.verdict);
        assert_eq!(bd1.final_score, bd2.final_score);
        assert_eq!(bd1.confidence, bd2.confidence);
    }

    // ── PCE override tests ────────────────────────────────────────────────────

    #[test]
    fn test_pce_c2pa_ai_generation_overrides_to_ai() {
        let w = default_weights();
        // Even with a very low prism_score (HUMAN signal), C2PA override wins
        let pce = PceSignals {
            c2pa_ai_generation: true,
            ..PceSignals::default()
        };
        let bd = score(0.05, false, "text", &w, &no_signals(), &pce);
        assert_eq!(
            bd.verdict,
            CcvlVerdict::Ai,
            "C2PA ai_generation must override verdict to AI"
        );
        assert!(bd.explanation.contains("C2PA"));
    }

    #[test]
    fn test_pce_watermark_overrides_to_ai() {
        let w = default_weights();
        let pce = PceSignals {
            watermark_detected: true,
            ..PceSignals::default()
        };
        let bd = score(0.05, false, "text", &w, &no_signals(), &pce);
        assert_eq!(
            bd.verdict,
            CcvlVerdict::Ai,
            "LLM watermark must override verdict to AI"
        );
        assert!(bd.explanation.contains("watermark"));
    }

    #[test]
    fn test_pce_temporal_inconsistency_flags_low_confidence() {
        let w = default_weights();
        // prism_score=0.05 → HUMAN verdict
        let pce = PceSignals {
            temporal_consistent: Some(false),
            ..PceSignals::default()
        };
        let bd = score(0.05, false, "text", &w, &no_signals(), &pce);
        // Verdict stays HUMAN but is flagged LOW_CONFIDENCE
        assert_eq!(bd.verdict, CcvlVerdict::Human);
        assert_eq!(
            bd.risk_level, "LOW_CONFIDENCE",
            "temporal inconsistency must set LOW_CONFIDENCE"
        );
    }

    #[test]
    fn test_pce_high_provenance_improves_legacy_score() {
        let w = default_weights();
        let baseline = score(0.0, false, "text", &w, &no_signals(), &no_pce());
        let with_pce = score(
            0.0,
            false,
            "text",
            &w,
            &no_signals(),
            &PceSignals {
                provenance_score: Some(1.0),
                ..PceSignals::default()
            },
        );
        assert!(
            with_pce.ccvl_score > baseline.ccvl_score,
            "high provenance must improve ccvl_score"
        );
    }

    // ── Phase 17: Reclassification unit tests ─────────────────────────────────

    #[test]
    fn test_rule1_high_prism_reclassifies_to_ai() {
        // prism=0.80 → enters UNCERTAIN zone initially.
        // confidence(sigmoid(0.8)) ≥ 0.55 and prism ≥ 0.75 → Rule 1 fires.
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Uncertain,
            0.80,          // prism_score
            Some(0.30),    // pce_score
            Some(0.30),    // neca_score
            0.55,          // fused_score
            0.60,          // confidence
        );
        assert_eq!(v, CcvlVerdict::Ai);
        assert_eq!(rule, ReclassifyRule::HighPrism);
    }

    #[test]
    fn test_rule2_prism_neca_agreement_reclassifies() {
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Uncertain,
            0.65,          // prism ≥ 0.60
            Some(0.30),    // pce (not relevant)
            Some(0.65),    // neca ≥ 0.60
            0.55,
            0.40,
        );
        assert_eq!(v, CcvlVerdict::Ai);
        assert_eq!(rule, ReclassifyRule::PrismNecaAgreement);
    }

    #[test]
    fn test_rule3_prism_pce_agreement_reclassifies() {
        // PCE < 0.55 means WEAK provenance (origin is suspicious).
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Uncertain,
            0.65,          // prism ≥ 0.60
            Some(0.40),    // pce < 0.55 (weak provenance → AI-leaning)
            Some(0.30),    // neca
            0.55,
            0.40,
        );
        assert_eq!(v, CcvlVerdict::Ai);
        assert_eq!(rule, ReclassifyRule::PrismPceAgreement);
    }

    #[test]
    fn test_rule4_strong_human_reclassifies() {
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Uncertain,
            0.20,          // prism < 0.30
            Some(0.30),
            Some(0.30),
            0.20,          // fused < 0.25
            0.60,
        );
        assert_eq!(v, CcvlVerdict::Human);
        assert_eq!(rule, ReclassifyRule::StrongHuman);
    }

    #[test]
    fn test_genuine_uncertainty_stays_uncertain() {
        // No rule should fire: all signals are middling.
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Uncertain,
            0.50,          // prism < 0.60
            Some(0.40),
            Some(0.45),
            0.48,
            0.30,
        );
        assert_eq!(v, CcvlVerdict::Uncertain);
        assert_eq!(rule, ReclassifyRule::None);
    }

    #[test]
    fn test_already_ai_not_reclassified() {
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Ai,
            0.90,
            Some(0.30),
            Some(0.80),
            0.85,
            0.80,
        );
        assert_eq!(v, CcvlVerdict::Ai);
        assert_eq!(rule, ReclassifyRule::None);
    }

    #[test]
    fn test_already_human_not_reclassified() {
        let (v, rule) = reclassify_uncertain(
            &CcvlVerdict::Human,
            0.10,
            Some(0.80),
            Some(0.20),
            0.10,
            0.80,
        );
        assert_eq!(v, CcvlVerdict::Human);
        assert_eq!(rule, ReclassifyRule::None);
    }

    #[test]
    fn test_reclassification_is_deterministic() {
        for _ in 0..100 {
            let (v, rule) = reclassify_uncertain(
                &CcvlVerdict::Uncertain,
                0.65,
                Some(0.30),
                Some(0.65),
                0.55,
                0.40,
            );
            assert_eq!(v, CcvlVerdict::Ai);
            assert_eq!(rule, ReclassifyRule::PrismNecaAgreement);
        }
    }
}
