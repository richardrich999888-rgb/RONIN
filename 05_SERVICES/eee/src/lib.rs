//! kairon-eee — Explainability Engine
//!
//! Pure, deterministic, zero-I/O library.
//! Same inputs always produce the same outputs — no randomness, no clocks, no external calls.
//!
//! ## Outputs
//! - `decision_basis`       — 3–5 ordered reasons mapping directly to input signals
//! - `evidence`             — per-domain evidence strings (provenance / entropy / statistical / consensus)
//! - `explainability_trace` — step-by-step pipeline trace
//! - `confidence`           — abs(trust_score − 0.5) × 2, clamped [0,1]
//! - `risk_level`           — LOW | MEDIUM | HIGH (from trust_score thresholds)

use serde::{Deserialize, Serialize};

// ── Public types ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrismSignalsIn {
    pub entropy_score: f64,
    pub sentence_variance: f64,
    pub repetition_score: f64,
    pub structure_score: f64,
}

/// All inputs required by the Explainability Engine.
#[derive(Debug, Clone)]
pub struct EeeInput<'a> {
    /// Final CCVL trust score ∈ [0,1].  Higher = more trustworthy / human.
    pub trust_score: f64,
    /// Raw PRISM detection score ∈ [0,1].  Higher = more AI.
    pub prism_score: f64,
    /// NECA entropy AI-score ∈ [0,1]. None if NECA not run.
    pub neca_score: Option<f64>,
    /// PCE aggregate provenance score ∈ [0,1]. None if PCE unavailable.
    pub pce_score: Option<f64>,
    /// PRISM statistical signals (text only — None for image/video/audio).
    pub signals: Option<&'a PrismSignalsIn>,
    /// PCE: C2PA manifest contains ai_generation action.
    pub pce_c2pa_ai: bool,
    /// PCE: LLM statistical watermark detected.
    pub pce_watermark: bool,
    /// PCE: temporal consistency across timestamp chain.
    pub pce_temporal: Option<bool>,
    /// Content type string: "text" | "image" | "video" | "audio".
    pub content_type: &'a str,
    /// CCVL tri-state verdict string: "AI" | "HUMAN" | "UNCERTAIN".
    pub ccvl_verdict: &'a str,
    /// CCVL risk level string forwarded as-is into evidence.
    pub risk_level: &'a str,
    /// CCVL fused score (ccvl_score).
    pub ccvl_score: f64,
    /// Canonical confidence, computed ONCE by the gateway.
    /// Phase 17: this is the SINGLE source of truth — EEE does NOT recompute.
    pub confidence: f64,
}

/// Evidence block: one human-readable string per evidence domain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceBlock {
    pub provenance: String,
    pub entropy: String,
    pub statistical: String,
    pub consensus: String,
}

/// Full output from the Explainability Engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EeeOutput {
    pub confidence: f64,
    pub risk_level: String,
    pub decision_basis: Vec<String>,
    pub evidence: EvidenceBlock,
    pub explainability_trace: Vec<String>,
}

// ── Confidence ────────────────────────────────────────────────────────────────

/// abs(trust_score − 0.5) × 2, clamped [0,1].
fn compute_confidence(trust_score: f64) -> f64 {
    ((trust_score - 0.5).abs() * 2.0).clamp(0.0, 1.0)
}

// ── Risk level ────────────────────────────────────────────────────────────────

fn compute_risk_level(trust_score: f64) -> &'static str {
    if trust_score < 0.30 {
        "HIGH"
    } else if trust_score < 0.60 {
        "MEDIUM"
    } else {
        "LOW"
    }
}

// ── Decision basis ────────────────────────────────────────────────────────────

/// Generate 3–5 deterministic, signal-mapped reasons for the decision.
///
/// Ordering is fixed and deterministic: provenance → entropy → statistical
/// → temporal → prism_score. Fallbacks pad to 3 if needed.
fn build_decision_basis(input: &EeeInput) -> Vec<String> {
    let mut basis: Vec<String> = Vec::with_capacity(5);

    // ── 1. Provenance ─────────────────────────────────────────────────────────
    if input.pce_c2pa_ai {
        basis.push("C2PA manifest declares AI-generated content".to_owned());
    } else if input.pce_watermark {
        basis.push("LLM statistical watermark detected in content".to_owned());
    } else {
        match input.pce_score {
            None => {
                basis.push("No provenance metadata submitted — origin unverifiable".to_owned());
            }
            Some(s) if s < 0.35 => {
                basis.push(format!(
                    "Provenance score {:.2} — no valid cryptographic origin chain",
                    s
                ));
            }
            Some(s) if s > 0.75 => {
                basis.push(format!(
                    "Provenance score {:.2} — strong cryptographic chain verified",
                    s
                ));
            }
            Some(s) => {
                basis.push(format!(
                    "Provenance score {:.2} — partial evidence available",
                    s
                ));
            }
        }
    }

    // ── 2. Entropy (NECA) ─────────────────────────────────────────────────────
    match input.neca_score {
        None => {
            basis.push("Entropy analysis unavailable for this content type".to_owned());
        }
        Some(s) if s > 0.65 => {
            basis.push(format!(
                "Entropy production rate {:.2} consistent with LLM generation",
                s
            ));
        }
        Some(s) if s < 0.45 => {
            basis.push(format!(
                "Low entropy production rate {:.2} — below LLM equilibrium threshold",
                s
            ));
        }
        Some(s) => {
            basis.push(format!(
                "Entropy signals in neutral zone ({:.2}) — insufficient differentiation",
                s
            ));
        }
    }

    // ── 3. Statistical signals (text) / vision score (non-text) ───────────────
    if let Some(s) = input.signals {
        if s.repetition_score > 0.70 {
            basis.push(format!(
                "High repetition score {:.2} detected in token distribution",
                s.repetition_score
            ));
        } else if s.structure_score > 0.70 {
            basis.push(format!(
                "High structural uniformity {:.2} characteristic of AI generation",
                s.structure_score
            ));
        } else if s.entropy_score > 0.85 {
            basis.push(format!(
                "Token entropy {:.2} indicates natural language variation",
                s.entropy_score
            ));
        } else if s.sentence_variance < 0.20 {
            basis.push(format!(
                "Low sentence variance {:.2} consistent with AI patterning",
                s.sentence_variance
            ));
        } else {
            basis.push(format!(
                "PRISM statistical analysis: repetition={:.2} structure={:.2} entropy={:.2}",
                s.repetition_score, s.structure_score, s.entropy_score
            ));
        }
    } else {
        // Non-text: report vision score
        if input.prism_score > 0.70 {
            basis.push(format!(
                "Vision analysis score {:.2} exceeds AI detection threshold",
                input.prism_score
            ));
        } else if input.prism_score < 0.30 {
            basis.push(format!(
                "Vision analysis score {:.2} below AI detection threshold",
                input.prism_score
            ));
        } else {
            basis.push(format!(
                "Vision model returned neutral score {:.2} (model in fallback mode)",
                input.prism_score
            ));
        }
    }

    // ── 4. Temporal consistency ───────────────────────────────────────────────
    if input.pce_temporal == Some(false) {
        basis.push("Temporal metadata inconsistency detected across provenance chain".to_owned());
    }

    // ── 5. PRISM ensemble score (only when clearly decisive) ──────────────────
    if basis.len() < 5 {
        if input.prism_score > 0.80 {
            basis.push(format!(
                "PRISM ensemble score {:.2} indicates high AI generation probability",
                input.prism_score
            ));
        } else if input.prism_score < 0.20 {
            basis.push(format!(
                "PRISM ensemble score {:.2} indicates high human origin probability",
                input.prism_score
            ));
        }
    }

    // ── Pad to minimum 3 ──────────────────────────────────────────────────────
    while basis.len() < 3 {
        let idx = basis.len();
        basis.push(match idx {
            0 => "Content authenticity could not be independently verified".to_owned(),
            1 => {
                if input.trust_score < 0.5 {
                    "Multiple signals indicate AI-like content characteristics".to_owned()
                } else {
                    "Signals are consistent with human-generated content".to_owned()
                }
            }
            _ => "Multi-signal fusion evaluation completed".to_owned(),
        });
    }

    // Cap at 5
    basis.truncate(5);
    basis
}

// ── Evidence block ────────────────────────────────────────────────────────────

fn build_evidence(input: &EeeInput) -> EvidenceBlock {
    let provenance = if input.pce_c2pa_ai {
        "PCE: C2PA manifest contains ai_generation action — content self-declares AI origin"
            .to_owned()
    } else if input.pce_watermark {
        "PCE: LLM statistical watermark detected — near-certain AI generation evidence".to_owned()
    } else {
        match input.pce_score {
            None => "PCE: unavailable — no provenance data collected".to_owned(),
            Some(s) if s > 0.70 => {
                format!(
                    "PCE: score={:.3} — strong cryptographic provenance chain verified",
                    s
                )
            }
            Some(s) if s < 0.35 => {
                format!(
                    "PCE: score={:.3} — no valid metadata, origin unverifiable",
                    s
                )
            }
            Some(s) => {
                format!("PCE: score={:.3} — partial provenance evidence", s)
            }
        }
    };

    let entropy = match input.neca_score {
        None => "NECA: not run — entropy signals unavailable for this content type".to_owned(),
        Some(s) if s > 0.65 => {
            format!(
                "NECA: score={:.3} — near-equilibrium entropy, LLM generation pattern",
                s
            )
        }
        Some(s) if s < 0.45 => {
            format!(
                "NECA: score={:.3} — high entropy variance, human authorship pattern",
                s
            )
        }
        Some(s) => {
            format!("NECA: score={:.3} — neutral entropy zone, inconclusive", s)
        }
    };

    let statistical = if let Some(s) = input.signals {
        format!(
            "PRISM text: repetition={:.3} entropy={:.3} structure={:.3} variance={:.3}",
            s.repetition_score, s.entropy_score, s.structure_score, s.sentence_variance
        )
    } else {
        format!(
            "PRISM vision: score={:.3} content_type={}",
            input.prism_score, input.content_type
        )
    };

    let consensus = format!(
        "CCVL fusion: trust={:.4} ccvl={:.4} verdict={} risk={}",
        input.trust_score, input.ccvl_score, input.ccvl_verdict, input.risk_level
    );

    EvidenceBlock {
        provenance,
        entropy,
        statistical,
        consensus,
    }
}

// ── Explainability trace ──────────────────────────────────────────────────────

fn build_trace(input: &EeeInput, policies_applied: &[String]) -> Vec<String> {
    let mut trace = Vec::with_capacity(8);

    trace.push(format!(
        "[1] PRISM: prism_score={:.4} content_type={}",
        input.prism_score, input.content_type
    ));

    trace.push(format!(
        "[2] PCE:   provenance_score={} c2pa_ai={} watermark={} temporal={}",
        input
            .pce_score
            .map(|s| format!("{:.4}", s))
            .unwrap_or_else(|| "N/A".to_owned()),
        input.pce_c2pa_ai,
        input.pce_watermark,
        input
            .pce_temporal
            .map(|b| b.to_string())
            .unwrap_or_else(|| "N/A".to_owned()),
    ));

    trace.push(format!(
        "[3] NECA:  neca_score={}",
        input
            .neca_score
            .map(|s| format!("{:.4}", s))
            .unwrap_or_else(|| "N/A".to_owned()),
    ));

    if let Some(s) = input.signals {
        trace.push(format!(
            "[4] PRISM signals: repetition={:.4} entropy={:.4} structure={:.4} variance={:.4}",
            s.repetition_score, s.entropy_score, s.structure_score, s.sentence_variance
        ));
    }

    trace.push(format!(
        "[5] CCVL:  ccvl_score={:.4} verdict={} risk={}",
        input.ccvl_score, input.ccvl_verdict, input.risk_level
    ));

    if policies_applied.is_empty() {
        trace.push("[6] Policy: no policy rules triggered".to_owned());
    } else {
        for (i, p) in policies_applied.iter().enumerate() {
            trace.push(format!("[{}] Policy: {}", 6 + i, p));
        }
    }

    trace.push(format!(
        "[{}] EEE:   trust_score={:.4} confidence={:.4} risk_level={}",
        6 + policies_applied.len().max(1),
        input.trust_score,
        input.confidence,
        compute_risk_level(input.trust_score),
    ));

    trace
}

// ── Public entry point ────────────────────────────────────────────────────────

/// Run the Explainability Engine.  Pure deterministic computation — no I/O.
///
/// Phase 17: `confidence` is taken from `input.confidence` (canonical value
/// computed once by the gateway).  EEE does NOT recompute confidence.
pub fn explain(input: &EeeInput, policies_applied: &[String]) -> EeeOutput {
    let confidence = input.confidence;
    let risk_level = compute_risk_level(input.trust_score).to_owned();
    let decision_basis = build_decision_basis(input);
    let evidence = build_evidence(input);
    let explainability_trace = build_trace(input, policies_applied);

    EeeOutput {
        confidence,
        risk_level,
        decision_basis,
        evidence,
        explainability_trace,
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input<'a>() -> EeeInput<'a> {
        EeeInput {
            trust_score: 0.25,
            prism_score: 0.85,
            neca_score: Some(0.72),
            pce_score: Some(0.30),
            signals: None,
            pce_c2pa_ai: false,
            pce_watermark: false,
            pce_temporal: None,
            content_type: "image",
            ccvl_verdict: "AI",
            risk_level: "HIGH",
            ccvl_score: 0.25,
            confidence: (0.25_f64 - 0.5).abs() * 2.0,  // canonical confidence for trust_score=0.25
        }
    }

    #[test]
    fn test_minimum_three_reasons() {
        let out = explain(&base_input(), &[]);
        assert!(
            out.decision_basis.len() >= 3,
            "must produce at least 3 decision reasons, got {}",
            out.decision_basis.len()
        );
    }

    #[test]
    fn test_maximum_five_reasons() {
        let out = explain(&base_input(), &[]);
        assert!(
            out.decision_basis.len() <= 5,
            "must not exceed 5 decision reasons, got {}",
            out.decision_basis.len()
        );
    }

    #[test]
    fn test_determinism() {
        let inp = base_input();
        let o1 = explain(&inp, &[]);
        let o2 = explain(&inp, &[]);
        assert_eq!(o1.decision_basis, o2.decision_basis);
        assert_eq!(o1.confidence, o2.confidence);
        assert_eq!(o1.risk_level, o2.risk_level);
    }

    #[test]
    fn test_confidence_formula() {
        // Phase 17: EEE now accepts canonical confidence as input,
        // but we still test it produces the right output.
        let mut inp = base_input();
        inp.trust_score = 0.0;
        inp.confidence = (0.0_f64 - 0.5).abs() * 2.0;  // 1.0
        assert!((explain(&inp, &[]).confidence - 1.0).abs() < 1e-10);
        // trust_score=0.5 → confidence=0.0
        inp.trust_score = 0.5;
        inp.confidence = (0.5_f64 - 0.5).abs() * 2.0;  // 0.0
        assert!((explain(&inp, &[]).confidence - 0.0).abs() < 1e-10);
        // trust_score=1.0 → confidence=1.0
        inp.trust_score = 1.0;
        inp.confidence = (1.0_f64 - 0.5).abs() * 2.0;  // 1.0
        assert!((explain(&inp, &[]).confidence - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_risk_level_thresholds() {
        let mut inp = base_input();
        inp.trust_score = 0.20;
        assert_eq!(explain(&inp, &[]).risk_level, "HIGH");
        inp.trust_score = 0.45;
        assert_eq!(explain(&inp, &[]).risk_level, "MEDIUM");
        inp.trust_score = 0.80;
        assert_eq!(explain(&inp, &[]).risk_level, "LOW");
    }

    #[test]
    fn test_c2pa_reason_maps_to_signal() {
        let mut inp = base_input();
        inp.pce_c2pa_ai = true;
        let out = explain(&inp, &[]);
        assert!(
            out.decision_basis[0].contains("C2PA"),
            "first reason must reference C2PA when c2pa_ai=true"
        );
    }

    #[test]
    fn test_watermark_reason_maps_to_signal() {
        let mut inp = base_input();
        inp.pce_watermark = true;
        let out = explain(&inp, &[]);
        assert!(out.decision_basis[0].to_lowercase().contains("watermark"));
    }

    #[test]
    fn test_text_repetition_reason() {
        let signals = PrismSignalsIn {
            entropy_score: 0.5,
            sentence_variance: 0.5,
            repetition_score: 0.90,
            structure_score: 0.5,
        };
        let mut inp = base_input();
        inp.signals = Some(&signals);
        inp.content_type = "text";
        let out = explain(&inp, &[]);
        assert!(
            out.decision_basis.iter().any(|r| r.contains("repetition")),
            "high repetition must appear in decision_basis"
        );
    }

    #[test]
    fn test_policy_trace_included() {
        let inp = base_input();
        let policies = vec!["HUMAN_SAFETY_BIAS: confidence < 0.4 → UNCERTAIN".to_owned()];
        let out = explain(&inp, &policies);
        assert!(out
            .explainability_trace
            .iter()
            .any(|t| t.contains("HUMAN_SAFETY_BIAS")));
    }

    #[test]
    fn test_evidence_fields_non_empty() {
        let out = explain(&base_input(), &[]);
        assert!(!out.evidence.provenance.is_empty());
        assert!(!out.evidence.entropy.is_empty());
        assert!(!out.evidence.statistical.is_empty());
        assert!(!out.evidence.consensus.is_empty());
    }
}
