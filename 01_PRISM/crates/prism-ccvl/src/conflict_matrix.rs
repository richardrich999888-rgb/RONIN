//! Conflict resolution matrix for CCVL.
//!
//! The conflict matrix is a deterministic 3-channel truth table.
//! For each combination of (Provenance, Detection, Watermark) determinations,
//! it prescribes the correct verdict and resolution rule.
//!
//! There are 4^3 = 64 combinations (Human/AI/Uncertain/Absent × 3 channels).
//! The matrix encodes the full priority ordering and Integrity Clash detection.

use crate::types::{
    AnomalyType, CcvlVerdict, ChannelType, ContentDetermination, ResolutionRule,
};

/// Resolves three channel determinations into a verdict using the conflict matrix.
///
/// # Resolution Priority
/// 1. EACD (Detection) is ground truth for content nature — it measures raw bytes
/// 2. Provenance is ground truth for what was declared
/// 3. Watermark is supplementary evidence
///
/// # Key Rules
/// - Provenance=Human + Detection=AI → `IntegrityClash` (regardless of watermark)
/// - Provenance=AI + Detection=Natural + Watermark=Absent → `PartialVerification` (mislabeled)
/// - Detection=Natural + Watermark=AI → `AnomalousConflict(PossibleWatermarkSpoofing)`
/// - Detection=AI + Watermark=Absent (when provenance is also absent) → `AnomalousConflict(PossibleWatermarkRemoval)`
pub fn resolve_matrix(
    provenance: &ContentDetermination,
    detection: &ContentDetermination,
    watermark: &ContentDetermination,
    prov_conf: f64,
    det_conf: f64,
    wm_conf: f64,
    eacd_override_threshold: f64,
) -> (CcvlVerdict, ResolutionRule) {
    use ContentDetermination::*;

    // Compute aggregate confidence (weighted by which channels are present)
    let aggregate_conf = aggregate_confidence(prov_conf, det_conf, wm_conf, provenance, detection, watermark);

    // ─── 1. Unanimous Agreement ───────────────────────────────────────────────
    if provenance == detection && detection == watermark {
        let rule = ResolutionRule::UnanimousAgreement;
        return match provenance {
            Human => (CcvlVerdict::VerifiedAuthentic { confidence: aggregate_conf }, rule),
            AiGenerated => (CcvlVerdict::VerifiedSynthetic { confidence: aggregate_conf }, rule),
            Uncertain | Absent => (CcvlVerdict::Indeterminate, ResolutionRule::InsufficientEvidence),
        };
    }

    // ─── 2. Integrity Clash: Provenance says Human but Detection says AI ─────
    // This is THE key case that no existing system handles.
    // Detection overrides provenance when above threshold.
    if *provenance == Human && *detection == AiGenerated && det_conf >= eacd_override_threshold {
        return (
            CcvlVerdict::IntegrityClash {
                provenance_claim: provenance.clone(),
                detection_result: detection.clone(),
                watermark_result: watermark.clone(),
                confidence: det_conf,
            },
            ResolutionRule::IntegrityClashDetected,
        );
    }

    // ─── 3. Anomalous Conflict: Detection=Natural but Watermark=AI ───────────
    // Possible adversarial watermark injection / spoofing attack.
    if *detection == Human && *watermark == AiGenerated && wm_conf >= eacd_override_threshold {
        return (
            CcvlVerdict::AnomalousConflict {
                signals: vec![], // signals added by resolver
                anomaly_type: AnomalyType::PossibleWatermarkSpoofing,
            },
            ResolutionRule::AnomalyDetected,
        );
    }

    // ─── 4. Anomalous Conflict: Detection=AI but Watermark=Absent, Provenance absent too ─
    // Possible watermark removal attack (UnMarker). No watermark but EACD says AI.
    if *detection == AiGenerated && *watermark == Absent && *provenance == Absent && det_conf >= eacd_override_threshold {
        return (
            CcvlVerdict::AnomalousConflict {
                signals: vec![],
                anomaly_type: AnomalyType::PossibleWatermarkRemoval,
            },
            ResolutionRule::AnomalyDetected,
        );
    }

    // ─── 5. Triple Disagreement ───────────────────────────────────────────────
    // All three channels report different non-absent values.
    if is_distinct_non_absent(provenance, detection, watermark) {
        return (
            CcvlVerdict::AnomalousConflict {
                signals: vec![],
                anomaly_type: AnomalyType::TripleDisagreement,
            },
            ResolutionRule::AnomalyDetected,
        );
    }

    // ─── 6. EACD Override: Detection disagrees with Provenance ───────────────
    // Detection is above override threshold — treat as ground truth.
    // IMPORTANT: Only override when detection DISAGREES with provenance
    if *detection != Uncertain && *detection != Absent
        && det_conf >= eacd_override_threshold
        && *provenance != *detection  // Check for disagreement
        && *provenance != ContentDetermination::Absent  // Provenance must be present
    {
        if *detection == Human {
            return (
                CcvlVerdict::PartialVerification {
                    agreeing_channels: vec![ChannelType::Detection],
                    determination: Human,
                    confidence: det_conf * 0.8, // partial — only detection active
                },
                ResolutionRule::EacdOverride,
            );
        } else if *detection == AiGenerated {
            return (
                CcvlVerdict::PartialVerification {
                    agreeing_channels: vec![ChannelType::Detection],
                    determination: AiGenerated,
                    confidence: det_conf * 0.8,
                },
                ResolutionRule::EacdOverride,
            );
        }
    }

    // ─── 7. Two-Channel Agreement (one absent/uncertain) ─────────────────────
    if let Some((verdict, rule)) = try_two_channel_agreement(provenance, detection, watermark, prov_conf, det_conf, wm_conf) {
        return (verdict, rule);
    }

    // ─── 8. Single-channel signals ────────────────────────────────────────────
    if let Some((verdict, rule)) = try_single_channel(provenance, detection, watermark, prov_conf, det_conf, wm_conf) {
        return (verdict, rule);
    }

    // ─── Fallback: All absent or uncertain ────────────────────────────────────
    (CcvlVerdict::Indeterminate, ResolutionRule::InsufficientEvidence)
}

/// Checks if all three are non-absent and all different from each other.
fn is_distinct_non_absent(a: &ContentDetermination, b: &ContentDetermination, c: &ContentDetermination) -> bool {
    use ContentDetermination::*;
    !matches!(a, Absent) && !matches!(b, Absent) && !matches!(c, Absent)
        && a != b && b != c && a != c
}

/// Attempts two-channel agreement resolution.
///
/// Requires exactly one channel to be `Absent` or `Uncertain`,
/// and the other two to agree.
fn try_two_channel_agreement(
    prov: &ContentDetermination,
    det: &ContentDetermination,
    wm: &ContentDetermination,
    prov_conf: f64,
    det_conf: f64,
    wm_conf: f64,
) -> Option<(CcvlVerdict, ResolutionRule)> {
    use ContentDetermination::*;

    // Helper: is a determination "meaningful" (not absent/uncertain)?
    let is_real = |d: &ContentDetermination| !matches!(d, Absent | Uncertain);

    // Check Provenance + Detection agree, Watermark absent/uncertain
    if is_real(prov) && is_real(det) && prov == det && !is_real(wm) {
        let conf = (prov_conf + det_conf) / 2.0 * 0.85; // slight penalty for missing watermark
        let channels = vec![ChannelType::Provenance, ChannelType::Detection];
        return Some(make_partial_or_verified(prov, channels, conf, ResolutionRule::TwoChannelAgreement));
    }

    // Check Provenance + Watermark agree, Detection absent/uncertain
    if is_real(prov) && is_real(wm) && prov == wm && !is_real(det) {
        let conf = (prov_conf + wm_conf) / 2.0 * 0.75; // larger penalty — EACD absent
        let channels = vec![ChannelType::Provenance, ChannelType::Watermark];
        return Some(make_partial_or_verified(prov, channels, conf, ResolutionRule::TwoChannelAgreement));
    }

    // Check Detection + Watermark agree, Provenance absent/uncertain
    if is_real(det) && is_real(wm) && det == wm && !is_real(prov) {
        let conf = (det_conf + wm_conf) / 2.0 * 0.85;
        let channels = vec![ChannelType::Detection, ChannelType::Watermark];
        return Some(make_partial_or_verified(det, channels, conf, ResolutionRule::TwoChannelAgreement));
    }

    None
}

/// Attempts single-channel resolution.
fn try_single_channel(
    prov: &ContentDetermination,
    det: &ContentDetermination,
    wm: &ContentDetermination,
    prov_conf: f64,
    det_conf: f64,
    _wm_conf: f64,
) -> Option<(CcvlVerdict, ResolutionRule)> {
    use ContentDetermination::*;

    let is_real = |d: &ContentDetermination| !matches!(d, Absent | Uncertain);

    // Detection alone (strong EACD signal, both others absent)
    if is_real(det) && !is_real(prov) && !is_real(wm) {
        let conf = det_conf * 0.6; // large penalty — single channel
        return Some((
            CcvlVerdict::PartialVerification {
                agreeing_channels: vec![ChannelType::Detection],
                determination: det.clone(),
                confidence: conf,
            },
            ResolutionRule::PartialAgreement,
        ));
    }

    // Provenance alone (no detection, no watermark)
    if is_real(prov) && !is_real(det) && !is_real(wm) {
        let conf = prov_conf * 0.5; // weakest claim — only provenance, no evidence
        return Some((
            CcvlVerdict::PartialVerification {
                agreeing_channels: vec![ChannelType::Provenance],
                determination: prov.clone(),
                confidence: conf,
            },
            ResolutionRule::PartialAgreement,
        ));
    }

    None
}

/// Helper to produce either VerifiedAuthentic/VerifiedSynthetic or PartialVerification.
///
/// If all three channels are agreeing we produce a Verified verdict;
/// if fewer channels agree we produce PartialVerification.
fn make_partial_or_verified(
    det: &ContentDetermination,
    channels: Vec<ChannelType>,
    conf: f64,
    rule: ResolutionRule,
) -> (CcvlVerdict, ResolutionRule) {
    use ContentDetermination::*;
    let all_three = channels.len() == 3;
    match det {
        Human if all_three => (CcvlVerdict::VerifiedAuthentic { confidence: conf }, rule),
        AiGenerated if all_three => (CcvlVerdict::VerifiedSynthetic { confidence: conf }, rule),
        Human | AiGenerated => (
            CcvlVerdict::PartialVerification {
                agreeing_channels: channels,
                determination: det.clone(),
                confidence: conf,
            },
            rule,
        ),
        _ => (CcvlVerdict::Indeterminate, ResolutionRule::InsufficientEvidence),
    }
}

/// Computes weighted aggregate confidence across all present channels.
///
/// Weights: Detection = 0.5, Provenance = 0.3, Watermark = 0.2
/// Only present (non-Absent, non-Uncertain) channels contribute.
pub fn aggregate_confidence(
    prov_conf: f64,
    det_conf: f64,
    wm_conf: f64,
    prov: &ContentDetermination,
    det: &ContentDetermination,
    wm: &ContentDetermination,
) -> f64 {
    use ContentDetermination::*;
    let (mut weighted_sum, mut weight_total) = (0.0, 0.0);

    if !matches!(det, Absent | Uncertain) {
        weighted_sum += det_conf * 0.50;
        weight_total += 0.50;
    }
    if !matches!(prov, Absent | Uncertain) {
        weighted_sum += prov_conf * 0.30;
        weight_total += 0.30;
    }
    if !matches!(wm, Absent | Uncertain) {
        weighted_sum += wm_conf * 0.20;
        weight_total += 0.20;
    }

    if weight_total > 0.0 {
        (weighted_sum / weight_total).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ContentDetermination::*;

    fn default_threshold() -> f64 {
        0.7
    }

    #[test]
    fn all_agree_human_is_verified_authentic() {
        let (verdict, rule) = resolve_matrix(&Human, &Human, &Human, 0.9, 0.9, 0.9, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::VerifiedAuthentic { .. }));
        assert_eq!(rule, ResolutionRule::UnanimousAgreement);
    }

    #[test]
    fn all_agree_ai_is_verified_synthetic() {
        let (verdict, rule) = resolve_matrix(&AiGenerated, &AiGenerated, &AiGenerated, 0.9, 0.9, 0.9, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::VerifiedSynthetic { .. }));
        assert_eq!(rule, ResolutionRule::UnanimousAgreement);
    }

    #[test]
    fn integrity_clash_provenance_human_detection_ai() {
        let (verdict, rule) = resolve_matrix(&Human, &AiGenerated, &AiGenerated, 0.9, 0.9, 0.9, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
        assert_eq!(rule, ResolutionRule::IntegrityClashDetected);
        assert!(verdict.is_deceptive());
    }

    #[test]
    fn integrity_clash_provenance_human_detection_ai_watermark_absent() {
        let (verdict, rule) = resolve_matrix(&Human, &AiGenerated, &Absent, 0.9, 0.85, 1.0, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
        assert_eq!(rule, ResolutionRule::IntegrityClashDetected);
    }

    #[test]
    fn anomalous_spoofing_detection_natural_watermark_ai() {
        let (verdict, _rule) = resolve_matrix(&Absent, &Human, &AiGenerated, 1.0, 0.9, 0.9, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::AnomalousConflict { anomaly_type: AnomalyType::PossibleWatermarkSpoofing, .. }));
    }

    #[test]
    fn anomalous_watermark_removal_all_absent_except_detection() {
        let (verdict, _) = resolve_matrix(&Absent, &AiGenerated, &Absent, 1.0, 0.9, 1.0, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::AnomalousConflict { anomaly_type: AnomalyType::PossibleWatermarkRemoval, .. }));
    }

    #[test]
    fn eacd_below_threshold_does_not_override_provenance() {
        // EACD says AI but confidence is below threshold → no override
        let (verdict, _) = resolve_matrix(&Human, &AiGenerated, &Absent, 0.9, 0.5, 1.0, default_threshold());
        // Should NOT be IntegrityClash — EACD confidence too low
        assert!(!matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn provenance_ai_detection_human_is_partial_not_clash() {
        // AI provenance + Natural EACD → mislabeled (not a lie, just wrong label)
        let (verdict, _) = resolve_matrix(&AiGenerated, &Human, &Absent, 0.9, 0.9, 1.0, default_threshold());
        // Should be partial/EACD override, not IntegrityClash (clash requires Human provenance + AI detection)
        assert!(!matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn two_channel_agreement_prov_det_wm_absent() {
        let (verdict, rule) = resolve_matrix(&Human, &Human, &Absent, 0.9, 0.9, 1.0, default_threshold());
        // Provenance + Detection agree, watermark absent → PartialVerification
        assert!(matches!(verdict, CcvlVerdict::PartialVerification { .. }));
        assert_eq!(rule, ResolutionRule::TwoChannelAgreement);
    }

    #[test]
    fn two_channel_agreement_det_wm_prov_absent() {
        let (verdict, rule) = resolve_matrix(&Absent, &AiGenerated, &AiGenerated, 1.0, 0.85, 0.85, default_threshold());
        assert!(matches!(verdict, CcvlVerdict::PartialVerification { .. }));
        assert_eq!(rule, ResolutionRule::TwoChannelAgreement);
    }

    #[test]
    fn all_absent_is_indeterminate() {
        let (verdict, rule) = resolve_matrix(&Absent, &Absent, &Absent, 1.0, 1.0, 1.0, default_threshold());
        assert_eq!(verdict, CcvlVerdict::Indeterminate);
        assert_eq!(rule, ResolutionRule::InsufficientEvidence);
    }

    #[test]
    fn all_uncertain_is_indeterminate() {
        let (verdict, rule) = resolve_matrix(&Uncertain, &Uncertain, &Uncertain, 0.5, 0.5, 0.5, default_threshold());
        assert_eq!(verdict, CcvlVerdict::Indeterminate);
        assert_eq!(rule, ResolutionRule::InsufficientEvidence);
    }

    #[test]
    fn aggregate_confidence_weights_detection_highest() {
        let conf = aggregate_confidence(0.9, 1.0, 0.8, &Human, &Human, &Human);
        // Detection weight=0.50, Provenance=0.30, Watermark=0.20
        // weighted_sum = 1.0*0.5 + 0.9*0.3 + 0.8*0.2 = 0.5 + 0.27 + 0.16 = 0.93
        assert!((conf - 0.93).abs() < 0.001, "Expected 0.93, got {}", conf);
    }

    #[test]
    fn confidence_clipped_to_one() {
        let conf = aggregate_confidence(1.0, 1.0, 1.0, &Human, &Human, &Human);
        assert!(conf <= 1.0);
    }

    #[test]
    fn deterministic_same_inputs_same_output() {
        let inputs = (&Human, &AiGenerated, &AiGenerated, 0.9, 0.85, 0.8, 0.7_f64);
        let (v1, r1) = resolve_matrix(inputs.0, inputs.1, inputs.2, inputs.3, inputs.4, inputs.5, inputs.6);
        let (v2, r2) = resolve_matrix(inputs.0, inputs.1, inputs.2, inputs.3, inputs.4, inputs.5, inputs.6);
        assert_eq!(r1, r2);
        assert_eq!(v1.label(), v2.label());
    }
}
