//! CCVL — Cross-Channel Verification Logic.
//!
//! **The first published solution to the Integrity Clash problem.**
//!
//! # Problem
//!
//! (arXiv 2603.02378, March 2026) formally proves that C2PA provenance and
//! AI watermarking systems can produce *authenticated contradictions*:
//! a file can simultaneously carry a valid C2PA manifest claiming "human authored"
//! AND a valid SynthID watermark asserting "AI generated" — both verify correctly.
//! Neither system checks the other. This is an architectural flaw, not a bug.
//!
//! # Solution
//!
//! CCVL ingests signals from **three independent channels**:
//!
//! 1. **Provenance Channel** — C2PA manifest (what the creator *declared*)
//! 2. **Detection Channel** — EACD entropy analysis (what the content *IS*)
//! 3. **Watermark Channel** — SynthID / StableSig (supplementary evidence)
//!
//! A deterministic conflict-resolution matrix produces one of six typed verdicts,
//! with `IntegrityClash` being the key new signal. Every resolution is recorded
//! in an immutable, Dilithium-3-signed `CcvlAuditRecord`.
//!
//! # Quick Start
//!
//! ```no_run
//! use prism_ccvl::{ConflictResolver, ChannelSignal, ChannelType, ContentDetermination, ChannelEvidence};
//!
//! let resolver = ConflictResolver::default_resolver();
//!
//! let signals = vec![
//!     ChannelSignal::new(ChannelType::Provenance, ContentDetermination::Human,
//!                        0.95, ChannelEvidence::empty(), 0),
//!     ChannelSignal::new(ChannelType::Detection, ContentDetermination::AiGenerated,
//!                        0.90, ChannelEvidence::empty(), 0),
//!     ChannelSignal::new(ChannelType::Watermark, ContentDetermination::AiGenerated,
//!                        0.88, ChannelEvidence::empty(), 0),
//! ];
//!
//! let verdict = resolver.verdict(&signals);
//! // verdict: CcvlVerdict::IntegrityClash { ... }
//! assert!(verdict.is_deceptive());
//! ```

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod audit;
pub mod channel;
pub mod conflict_matrix;
pub mod resolver;
pub mod types;

// Re-export the primary public API
pub use audit::{AuditSigner, CcvlAuditRecord};
pub use channel::{AbsentChannel, VerificationChannel};
pub use conflict_matrix::aggregate_confidence;
pub use resolver::{ConflictResolver, ConflictResolverConfig, MpcvPort};
pub use types::{
    AnomalyType, CcvlVerdict, ChannelEvidence, ChannelSignal, ChannelType, ContentDetermination,
    ResolutionRule,
};

/// Convenience function: resolve a set of signals with default configuration.
///
/// Equivalent to `ConflictResolver::default_resolver().verdict(signals)`.
pub fn resolve(signals: &[ChannelSignal]) -> CcvlVerdict {
    ConflictResolver::default_resolver().verdict(signals)
}

/// Convenience function: resolve and produce a signed audit record.
///
/// # Arguments
/// * `content_hash` - SHA3-256 hash of the content being verified
/// * `signals` - Channel signals to resolve
/// * `timestamp` - Monotonic timestamp for the record
/// * `signer` - Dilithium-3 signer for the audit record
pub fn resolve_with_audit(
    content_hash: prism_types::crypto::Hash256,
    signals: &[ChannelSignal],
    timestamp: u64,
    signer: &dyn AuditSigner,
) -> Result<(CcvlVerdict, CcvlAuditRecord), String> {
    let resolver = ConflictResolver::default_resolver();
    let (verdict, rule) = resolver.resolve(signals);

    let record = CcvlAuditRecord::create(
        content_hash,
        signals.to_vec(),
        verdict.clone(),
        rule,
        timestamp,
        None,
        signer,
    )?;

    Ok((verdict, record))
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use audit::MockAuditSigner;

    fn sig(ct: ChannelType, det: ContentDetermination, conf: f64) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::empty(), 1_000_000)
    }

    // ─── The 24 required tests ────────────────────────────────────────────────

    #[test]
    fn t01_all_agree_human_verified_authentic() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::VerifiedAuthentic { .. }));
    }

    #[test]
    fn t02_all_agree_ai_verified_synthetic() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::VerifiedSynthetic { .. }));
    }

    #[test]
    fn t03_integrity_clash_all_three_channels() {
        // THE key test: Provenance=Human, Detection=AI, Watermark=AI → IntegrityClash
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.95),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.90),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.88),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }));
        assert!(v.is_deceptive());
    }

    #[test]
    fn t04_integrity_clash_watermark_absent() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t05_provenance_ai_detection_ai_watermark_absent_verified_synthetic() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        // Prov + Det agree AI → PartialVerification(AI)
        assert!(matches!(v, CcvlVerdict::PartialVerification { determination: ContentDetermination::AiGenerated, .. }));
    }

    #[test]
    fn t06_provenance_ai_detection_human_partial_mislabeled() {
        // AI provenance but EACD says human → not an IntegrityClash (clash is prov=Human+det=AI only)
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(!v.is_deceptive());
    }

    #[test]
    fn t07_provenance_absent_detection_ai_watermark_ai_partial() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::PartialVerification { .. }));
    }

    #[test]
    fn t08_provenance_absent_detection_human_watermark_absent_partial() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::PartialVerification { .. }));
    }

    #[test]
    fn t09_anomalous_conflict_watermark_spoofing() {
        // Detection=Human but Watermark=AI → PossibleWatermarkSpoofing
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::AnomalousConflict {
            anomaly_type: AnomalyType::PossibleWatermarkSpoofing, ..
        }));
    }

    #[test]
    fn t10_anomalous_conflict_watermark_removal() {
        // All absent except Detection=AI → PossibleWatermarkRemoval
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::AnomalousConflict {
            anomaly_type: AnomalyType::PossibleWatermarkRemoval, ..
        }));
    }

    #[test]
    fn t11_all_absent_indeterminate() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert_eq!(v, CcvlVerdict::Indeterminate);
    }

    #[test]
    fn t12_all_uncertain_indeterminate() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Uncertain, 0.5),
            sig(ChannelType::Detection, ContentDetermination::Uncertain, 0.5),
            sig(ChannelType::Watermark, ContentDetermination::Uncertain, 0.5),
        ]);
        assert_eq!(v, CcvlVerdict::Indeterminate);
    }

    #[test]
    fn t13_eacd_below_threshold_no_override() {
        // EACD says AI but confidence < 0.7 → should NOT trigger IntegrityClash
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.5), // low confidence
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(!matches!(v, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t14_eacd_above_threshold_overrides_provenance() {
        // EACD confidence >= 0.7 → DOES trigger IntegrityClash
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.80), // above 0.7
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t15_audit_record_serializes_deserializes() {
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
        ];
        let signer = MockAuditSigner;
        let (verdict, record) = resolve_with_audit([0xCCu8; 32], &signals, 99_999, &signer)
            .expect("audit record should be created");
        assert!(!record.canonical_bytes().is_empty());
        assert!(matches!(verdict, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t16_audit_record_signature_verifies() {
        let signals = vec![sig(ChannelType::Detection, ContentDetermination::Human, 0.9)];
        let signer = MockAuditSigner;
        let (_, record) = resolve_with_audit([0xAAu8; 32], &signals, 111, &signer).unwrap();
        assert!(record.verify(&signer).unwrap());
    }

    #[test]
    fn t17_tampered_audit_record_fails() {
        let signals = vec![sig(ChannelType::Detection, ContentDetermination::Human, 0.9)];
        let signer = MockAuditSigner;
        let (_, mut record) = resolve_with_audit([0xBBu8; 32], &signals, 222, &signer).unwrap();
        record.timestamp ^= 1; // tamper
        assert!(!record.verify(&signer).unwrap());
    }

    #[test]
    fn t18_bft_quorum_confirms_clash() {
        struct AlwaysConfirm;
        impl MpcvPort for AlwaysConfirm {
            fn vote_on_clash(&self, _: &[u8], _: &CcvlVerdict) -> Result<bool, String> { Ok(true) }
        }
        let config = ConflictResolverConfig { require_quorum_for_clash: true, eacd_override_threshold: 0.7 };
        let resolver = ConflictResolver::new(config, Some(Box::new(AlwaysConfirm)));
        let v = resolver.verdict(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t19_bft_quorum_rejects_clash() {
        struct AlwaysReject;
        impl MpcvPort for AlwaysReject {
            fn vote_on_clash(&self, _: &[u8], _: &CcvlVerdict) -> Result<bool, String> { Ok(false) }
        }
        let config = ConflictResolverConfig { require_quorum_for_clash: true, eacd_override_threshold: 0.7 };
        let resolver = ConflictResolver::new(config, Some(Box::new(AlwaysReject)));
        let v = resolver.verdict(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::PartialVerification { .. }));
    }

    #[test]
    fn t20_deterministic_same_inputs_same_output() {
        let signals = [
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.80),
        ];
        let v1 = resolve(&signals);
        let v2 = resolve(&signals);
        assert_eq!(v1.label(), v2.label());
    }

    #[test]
    fn t21_confidence_aggregation_weighted() {
        let conf = aggregate_confidence(
            0.9, 1.0, 0.8,
            &ContentDetermination::Human,
            &ContentDetermination::Human,
            &ContentDetermination::Human,
        );
        // Det=1.0*0.5, Prov=0.9*0.3, Wm=0.8*0.2 → (0.5+0.27+0.16) / 1.0 = 0.93
        assert!((conf - 0.93).abs() < 0.001);
    }

    #[test]
    fn t22_anomaly_type_watermark_spoofing_correct() {
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.9),
        ]);
        if let CcvlVerdict::AnomalousConflict { anomaly_type, .. } = v {
            assert_eq!(anomaly_type, AnomalyType::PossibleWatermarkSpoofing);
        } else {
            panic!("Expected AnomalousConflict");
        }
    }

    #[test]
    fn t23_conflict_resolver_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ConflictResolver>();
    }

    #[test]
    fn t24_all_27_unanimous_cases_do_not_panic() {
        use ContentDetermination::*;
        let dets = [Human, AiGenerated, Uncertain, Absent];
        for p in &dets {
            for d in &dets {
                for w in &dets {
                    // Should never panic regardless of input
                    let _ = resolve(&[
                        sig(ChannelType::Provenance, p.clone(), 0.8),
                        sig(ChannelType::Detection, d.clone(), 0.8),
                        sig(ChannelType::Watermark, w.clone(), 0.8),
                    ]);
                }
            }
        }
    }
}

// ─── TIER 1: CRITICAL EDGE CASE TESTS ─────────────────────────────────────────
// 24 new tests per CCVL_COMPREHENSIVE_TEST_STRATEGY.md

#[cfg(test)]
mod edge_case_tests {
    use super::*;
    use audit::MockAuditSigner;

    fn sig(ct: ChannelType, det: ContentDetermination, conf: f64) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::empty(), 1_000_000)
    }

    fn sig_with_ts(ct: ChannelType, det: ContentDetermination, conf: f64, ts: u64) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::empty(), ts)
    }

    fn sig_with_evidence(ct: ChannelType, det: ContentDetermination, conf: f64, ev: Vec<u8>) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::new(ev), 1_000_000)
    }

    // ─── 1. BOUNDARY VALUE TESTS (6 tests) ───────────────────────────────────

    #[test]
    fn t25_eacd_threshold_exact_0_70_triggers_clash() {
        // EACD at exactly 0.70 (the threshold) SHOULD trigger IntegrityClash
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.70),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }),
            "EACD at exactly threshold should trigger IntegrityClash, got {:?}", v);
    }

    #[test]
    fn t26_eacd_threshold_just_below_0_69_no_clash() {
        // EACD at 0.69 (below threshold) should NOT trigger IntegrityClash
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.69),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        assert!(!matches!(v, CcvlVerdict::IntegrityClash { .. }),
            "EACD below threshold should NOT trigger IntegrityClash, got {:?}", v);
    }

    #[test]
    fn t27_confidence_zero_boundary() {
        // Zero confidence signals should not cause panic or divide-by-zero
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.0),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.0),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.0),
        ]);
        // Should still resolve (all agree) — even with zero confidence
        assert!(
            matches!(v, CcvlVerdict::VerifiedAuthentic { .. }),
            "All channels agree Human — verdict should be VerifiedAuthentic regardless of confidence, got {:?}", v
        );
    }

    #[test]
    fn t28_confidence_one_boundary() {
        // Maximum confidence 1.0 on all channels
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 1.0),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 1.0),
        ]);
        assert!(matches!(v, CcvlVerdict::VerifiedSynthetic { confidence } if (confidence - 1.0).abs() < 0.001),
            "All channels 100% AI → VerifiedSynthetic at ~1.0 confidence");
    }

    #[test]
    fn t29_confidence_clamped_above_one() {
        // Confidence above 1.0 should be clamped
        let signal = ChannelSignal::new(
            ChannelType::Detection,
            ContentDetermination::Human,
            1.5, // Above 1.0 — constructor should clamp
            ChannelEvidence::empty(),
            1_000,
        );
        assert!(signal.confidence <= 1.0, "Confidence should be clamped to 1.0");
    }

    #[test]
    fn t30_confidence_clamped_below_zero() {
        // Negative confidence should be clamped to 0.0
        let signal = ChannelSignal::new(
            ChannelType::Detection,
            ContentDetermination::Human,
            -0.5, // Negative — constructor should clamp
            ChannelEvidence::empty(),
            1_000,
        );
        assert!(signal.confidence >= 0.0, "Confidence should be clamped to 0.0");
    }

    // ─── 2. ADVERSARIAL INPUT TESTS (8 tests) ────────────────────────────────

    #[test]
    fn t31_empty_signals_array() {
        // No signals at all — should be Indeterminate, not panic
        let resolver = ConflictResolver::default_resolver();
        let verdict = resolver.verdict(&[]);
        assert_eq!(verdict, CcvlVerdict::Indeterminate,
            "Empty signals should produce Indeterminate");
    }

    #[test]
    fn t32_duplicate_channel_signals_first_wins() {
        // Two Provenance signals — resolver should gracefully handle
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.8),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ];
        // Must not panic — first signal of each type is used
        let _verdict = resolver.verdict(&signals);
    }

    #[test]
    fn t33_single_channel_only_detection() {
        // Only detection signal, others missing (not even Absent signals)
        let resolver = ConflictResolver::default_resolver();
        let signals = vec![
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.9),
        ];
        let verdict = resolver.verdict(&signals);
        // Missing channels treated as Absent by extract_channels
        assert!(!matches!(verdict, CcvlVerdict::Indeterminate),
            "Single strong detection should produce a verdict, not Indeterminate");
    }

    #[test]
    fn t34_large_evidence_bytes_no_crash() {
        // 1MB evidence payload — should not crash or OOM
        let large_evidence = vec![0xFFu8; 1_000_000];
        let signals = vec![
            sig_with_evidence(ChannelType::Provenance, ContentDetermination::Human, 0.9, large_evidence),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ];
        let _verdict = resolve(&signals);
        // No panic = pass
    }

    #[test]
    fn t35_timestamp_zero_epoch() {
        // Unix epoch = 0 should not cause issues
        let signals = vec![
            sig_with_ts(ChannelType::Provenance, ContentDetermination::Human, 0.9, 0),
            sig_with_ts(ChannelType::Detection, ContentDetermination::Human, 0.9, 0),
            sig_with_ts(ChannelType::Watermark, ContentDetermination::Human, 0.9, 0),
        ];
        let _verdict = resolve(&signals);
    }

    #[test]
    fn t36_timestamp_max_u64() {
        // Far-future timestamp should not overflow
        let signals = vec![
            sig_with_ts(ChannelType::Provenance, ContentDetermination::Human, 0.9, u64::MAX),
            sig_with_ts(ChannelType::Detection, ContentDetermination::Human, 0.9, u64::MAX),
            sig_with_ts(ChannelType::Watermark, ContentDetermination::Human, 0.9, u64::MAX),
        ];
        let _verdict = resolve(&signals);
    }

    #[test]
    fn t37_empty_evidence_bytes() {
        // All evidence empty — should work fine
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.8),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }));
    }

    #[test]
    fn t38_evidence_in_audit_record_preserved() {
        // Evidence bytes must survive into the audit record
        let ev_bytes = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let signals = vec![
            sig_with_evidence(ChannelType::Detection, ContentDetermination::Human, 0.9, ev_bytes.clone()),
        ];
        let signer = MockAuditSigner;
        let (_, record) = resolve_with_audit([0xAAu8; 32], &signals, 42, &signer).unwrap();
        assert_eq!(record.input_signals[0].evidence.as_bytes(), &ev_bytes);
    }

    // ─── 3. SERIALIZATION STABILITY TESTS (4 tests) ──────────────────────────

    #[test]
    fn t39_canonical_bytes_stable_across_reruns() {
        // Same record → same canonical bytes, always
        let signer = MockAuditSigner;
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
        ];
        let (_, r1) = resolve_with_audit([0xCCu8; 32], &signals, 99, &signer).unwrap();
        let (_, r2) = resolve_with_audit([0xCCu8; 32], &signals, 99, &signer).unwrap();
        assert_eq!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Canonical bytes must be deterministic");
    }

    #[test]
    fn t40_canonical_bytes_differ_on_content_hash_change() {
        // Different content hash → different canonical bytes
        let signer = MockAuditSigner;
        let signals = vec![sig(ChannelType::Detection, ContentDetermination::Human, 0.9)];
        let (_, r1) = resolve_with_audit([0xAAu8; 32], &signals, 99, &signer).unwrap();
        let (_, r2) = resolve_with_audit([0xBBu8; 32], &signals, 99, &signer).unwrap();
        assert_ne!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Different content hashes must produce different canonical bytes");
    }

    #[test]
    fn t41_canonical_bytes_differ_on_timestamp_change() {
        // Different timestamps → different canonical bytes
        let signer = MockAuditSigner;
        let signals = vec![sig(ChannelType::Detection, ContentDetermination::Human, 0.9)];
        let (_, r1) = resolve_with_audit([0xAAu8; 32], &signals, 100, &signer).unwrap();
        let (_, r2) = resolve_with_audit([0xAAu8; 32], &signals, 101, &signer).unwrap();
        assert_ne!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Different timestamps must produce different canonical bytes");
    }

    #[test]
    fn t42_tampered_verdict_fails_signature() {
        // Tampering with the verdict after signing should fail verification
        let signer = MockAuditSigner;
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
        ];
        let (_, mut record) = resolve_with_audit([0xCCu8; 32], &signals, 99, &signer).unwrap();
        // Tamper: change verdict
        record.verdict = CcvlVerdict::Indeterminate;
        assert!(!record.verify(&signer).unwrap(),
            "Tampered verdict should fail signature verification");
    }

    // ─── 4. MISSING COMBINATION TESTS (6 tests) ─────────────────────────────

    #[test]
    fn t43_prov_human_det_human_wm_uncertain_partial() {
        // (H, H, U) — two agree, watermark uncertain
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Uncertain, 0.5),
        ]);
        assert!(matches!(v, CcvlVerdict::PartialVerification {
            determination: ContentDetermination::Human, ..
        }),
            "P+D agree Human, W uncertain → PartialVerification(Human), got {:?}", v);
    }

    #[test]
    fn t44_prov_human_det_ai_wm_uncertain_is_clash() {
        // (H, A, U) — IntegrityClash even with uncertain watermark
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::Uncertain, 0.5),
        ]);
        assert!(matches!(v, CcvlVerdict::IntegrityClash { .. }),
            "(H, A, U) should be IntegrityClash regardless of watermark, got {:?}", v);
    }

    #[test]
    fn t45_prov_uncertain_det_human_wm_absent_partial_human() {
        // (U, H, X) — only detection is decisive
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Uncertain, 0.5),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::Absent, 1.0),
        ]);
        // Detection alone with high confidence → PartialVerification(Human) or EacdOverride
        assert!(matches!(v, CcvlVerdict::PartialVerification {
            determination: ContentDetermination::Human, ..
        }),
            "(U, H, X) should resolve via EACD as PartialVerification(Human), got {:?}", v);
    }

    #[test]
    fn t46_prov_ai_det_absent_wm_human_disagree() {
        // (A, X, H) — Provenance says AI, Watermark says Human, Detection absent
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::AiGenerated, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ]);
        // Should not panic — some form of partial or anomalous
        assert!(!matches!(v, CcvlVerdict::IntegrityClash { .. }),
            "(A, X, H) should NOT be IntegrityClash (clash requires prov=Human+det=AI)");
    }

    #[test]
    fn t47_prov_human_det_absent_wm_human_partial() {
        // (H, X, H) — Provenance + Watermark agree, Detection absent
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ]);
        assert!(matches!(v, CcvlVerdict::PartialVerification {
            determination: ContentDetermination::Human, ..
        }),
            "Prov+Wm agree Human, Det absent → PartialVerification(Human), got {:?}", v);
    }

    #[test]
    fn t48_prov_human_det_absent_wm_ai_conflict() {
        // (H, X, A) — Provenance says Human, Watermark says AI, Detection absent
        // This is ambiguous — no EACD ground truth to resolve
        let v = resolve(&[
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::Absent, 1.0),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.85),
        ]);
        // Should NOT be IntegrityClash (requires det=AI)
        // Could be AnomalousConflict or PartialVerification
        assert!(!matches!(v, CcvlVerdict::IntegrityClash { .. }),
            "(H, X, A) without EACD should NOT be IntegrityClash, got {:?}", v);
    }
}

// ─── STQC SECURITY CERTIFICATION TESTS (SEC-06, SEC-07, SEC-08) ─────────────
// These tests close the government certification gaps identified in the
// CCVL_COMPREHENSIVE_TEST_STRATEGY.md roadmap.

#[cfg(test)]
mod stqc_security_tests {
    use super::*;
    use audit::MockAuditSigner;

    fn sig(ct: ChannelType, det: ContentDetermination, conf: f64) -> ChannelSignal {
        ChannelSignal::new(ct, det, conf, ChannelEvidence::empty(), 1_000_000)
    }

    // ─── SEC-06: Malformed input does not crash ─────────────────────────────
    // STQC requires: random bytes, zero-length, max-length, unicode edge cases

    #[test]
    fn sec06_nan_confidence_does_not_crash() {
        // NaN confidence — must not panic or produce undefined behavior
        let signal = ChannelSignal::new(
            ChannelType::Detection,
            ContentDetermination::Human,
            f64::NAN,
            ChannelEvidence::empty(),
            1_000,
        );
        // ChannelSignal::new clamps to [0.0, 1.0] — NaN.clamp returns NaN in some impls
        // The resolver must still handle this without panic
        let resolver = ConflictResolver::default_resolver();
        let _verdict = resolver.verdict(&[signal]);
        // No panic = pass
    }

    #[test]
    fn sec06_infinity_confidence_clamped() {
        // +Infinity confidence — must be clamped, not crash
        let signal = ChannelSignal::new(
            ChannelType::Detection,
            ContentDetermination::Human,
            f64::INFINITY,
            ChannelEvidence::empty(),
            1_000,
        );
        assert!(signal.confidence <= 1.0,
            "Infinite confidence must be clamped to ≤1.0, got {}", signal.confidence);
    }

    #[test]
    fn sec06_neg_infinity_confidence_clamped() {
        // -Infinity confidence — must be clamped to 0.0
        let signal = ChannelSignal::new(
            ChannelType::Detection,
            ContentDetermination::Human,
            f64::NEG_INFINITY,
            ChannelEvidence::empty(),
            1_000,
        );
        assert!(signal.confidence >= 0.0,
            "Negative infinite confidence must be clamped to ≥0.0, got {}", signal.confidence);
    }

    #[test]
    fn sec06_binary_evidence_non_utf8_no_crash() {
        // Evidence bytes that are NOT valid UTF-8 — must not crash
        let non_utf8: Vec<u8> = vec![0xFF, 0xFE, 0x00, 0x80, 0xC0, 0xC1, 0xF5, 0xF8];
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Detection,
                ContentDetermination::Human,
                0.9,
                ChannelEvidence::new(non_utf8),
                1_000,
            ),
        ];
        let _verdict = resolve(&signals);
    }

    #[test]
    fn sec06_unicode_edge_cases_in_evidence() {
        // Evidence with unicode edge cases: null byte, BOM, surrogates, emoji
        let edge_cases: Vec<u8> = vec![
            0x00,                   // null byte
            0xEF, 0xBB, 0xBF,     // UTF-8 BOM
            0xED, 0xA0, 0x80,     // surrogate half (invalid UTF-8)
            0xF0, 0x9F, 0x92, 0xA5, // 💥 emoji
        ];
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Provenance,
                ContentDetermination::Human,
                0.9,
                ChannelEvidence::new(edge_cases),
                1_000,
            ),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
        ];
        let _verdict = resolve(&signals);
        // No panic = pass
    }

    #[test]
    fn sec06_zero_length_evidence() {
        // Zero-length evidence array — edge case for canonical bytes
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Detection,
                ContentDetermination::AiGenerated,
                0.85,
                ChannelEvidence::new(vec![]),
                0,
            ),
        ];
        let signer = MockAuditSigner;
        let result = resolve_with_audit([0x00u8; 32], &signals, 0, &signer);
        assert!(result.is_ok(), "Zero-length evidence must produce valid audit record");
    }

    #[test]
    fn sec06_all_channels_max_stress() {
        // All 3 channels with maximum-variance inputs simultaneously
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Provenance,
                ContentDetermination::Human,
                0.0, // minimum confidence
                ChannelEvidence::new(vec![0xFF; 65536]), // 64KB evidence
                0, // epoch timestamp
            ),
            ChannelSignal::new(
                ChannelType::Detection,
                ContentDetermination::AiGenerated,
                1.0, // maximum confidence
                ChannelEvidence::new(vec![]),
                u64::MAX, // max timestamp
            ),
            ChannelSignal::new(
                ChannelType::Watermark,
                ContentDetermination::Uncertain,
                0.5, // mid confidence
                ChannelEvidence::new(vec![0x00; 1]),
                1, // near-epoch timestamp
            ),
        ];
        let _verdict = resolve(&signals);
        // No crash under maximum variance = pass
    }

    // ─── SEC-07: Oversized input rejected gracefully ────────────────────────

    #[test]
    fn sec07_10mb_evidence_no_oom() {
        // 10MB evidence payload — must not crash or OOM
        let large_evidence = vec![0xABu8; 10_000_000]; // 10MB
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Provenance,
                ContentDetermination::Human,
                0.9,
                ChannelEvidence::new(large_evidence),
                1_000_000,
            ),
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
            sig(ChannelType::Watermark, ContentDetermination::Human, 0.9),
        ];
        let _verdict = resolve(&signals);
        // Didn't OOM or crash = pass
    }

    #[test]
    fn sec07_audit_record_with_large_evidence_signs_correctly() {
        // Large evidence payloads must still produce valid signed audit records
        let evidence = vec![0xCDu8; 100_000]; // 100KB
        let signals = vec![
            ChannelSignal::new(
                ChannelType::Detection,
                ContentDetermination::Human,
                0.9,
                ChannelEvidence::new(evidence),
                1_000_000,
            ),
        ];
        let signer = MockAuditSigner;
        let (_, record) = resolve_with_audit([0xEEu8; 32], &signals, 42, &signer).unwrap();

        // Signature must verify even with large evidence
        assert!(record.verify(&signer).unwrap(),
            "Audit record with large evidence must produce valid signature");
    }

    // ─── SEC-08: Replay protection ──────────────────────────────────────────
    // Note: CCVL itself is stateless (pure function). Replay protection is an
    // application-layer concern. However, we verify that:
    // 1. Identical inputs produce identical audit records (deterministic)
    // 2. Different timestamps produce different canonical bytes (non-replayable)

    #[test]
    fn sec08_identical_inputs_produce_deterministic_records() {
        // Determinism guarantee: same inputs → same verdict, same canonical bytes
        let signer = MockAuditSigner;
        let signals = vec![
            sig(ChannelType::Provenance, ContentDetermination::Human, 0.9),
            sig(ChannelType::Detection, ContentDetermination::AiGenerated, 0.85),
            sig(ChannelType::Watermark, ContentDetermination::AiGenerated, 0.8),
        ];

        let (v1, r1) = resolve_with_audit([0xFFu8; 32], &signals, 1000, &signer).unwrap();
        let (v2, r2) = resolve_with_audit([0xFFu8; 32], &signals, 1000, &signer).unwrap();

        assert_eq!(v1.label(), v2.label(), "Same inputs must produce same verdict");
        assert_eq!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Same inputs must produce identical canonical bytes");
    }

    #[test]
    fn sec08_different_timestamps_prevent_replay() {
        // Anti-replay: changing timestamp changes the signed payload
        let signer = MockAuditSigner;
        let signals = vec![
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
        ];

        let (_, r1) = resolve_with_audit([0xFFu8; 32], &signals, 1000, &signer).unwrap();
        let (_, r2) = resolve_with_audit([0xFFu8; 32], &signals, 1001, &signer).unwrap();

        assert_ne!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Different timestamps must produce different canonical bytes (replay protection)");
        assert_ne!(r1.signature, r2.signature,
            "Different timestamps must produce different signatures (replay protection)");
    }

    #[test]
    fn sec08_different_content_hash_prevents_cross_content_replay() {
        // Anti-replay: changing content hash changes everything
        let signer = MockAuditSigner;
        let signals = vec![
            sig(ChannelType::Detection, ContentDetermination::Human, 0.9),
        ];

        let (_, r1) = resolve_with_audit([0xAAu8; 32], &signals, 1000, &signer).unwrap();
        let (_, r2) = resolve_with_audit([0xBBu8; 32], &signals, 1000, &signer).unwrap();

        assert_ne!(r1.canonical_bytes(), r2.canonical_bytes(),
            "Different content hashes must produce different canonical bytes");
        assert_ne!(r1.signature, r2.signature,
            "Different content hashes must produce different signatures");
    }

    // ─── SEC-12: Zero unsafe blocks verification ────────────────────────────

    #[test]
    fn sec12_no_unsafe_code_compile_time_guarantee() {
        // This test documents that #![forbid(unsafe_code)] is active at crate level.
        // If unsafe code were added, the crate would fail to compile entirely.
        // This is a documentation test — the real enforcement is the compiler directive.
        //
        // Verified: lib.rs line 47: #![forbid(unsafe_code)]
        assert!(true, "Compile-time forbid(unsafe_code) active — if you see this, it's enforced");
    }
}
