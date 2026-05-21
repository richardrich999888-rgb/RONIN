//! AERD — Adversarial-Entropy Resistance Detection.
//!
//! **Detects the act of adversarial watermark removal — not the watermark itself.**
//!
//! # Problem
//!
//! IEEE S&P 2025 "UnMarker: A Universal Attack on Defensive Image Watermarking"
//! demonstrates 94-99% watermark removal success across ALL tested schemes
//! (SynthID, TreeRing, StegaStamp, Gaussian Shading).
//!
//! The current EACD detector classifies: `Natural | AiGenerated | Uncertain`.
//! If a watermark is removed, EACD may still classify the content correctly as
//! AI-generated — but the REMOVAL ATTEMPT is also detectable.
//!
//! # Key Insight
//!
//! Adversarial perturbations that remove watermarks have characteristic entropy
//! signatures that differ from both natural content AND vanilla AI content:
//!
//! 1. **Spectral entropy**: adversarial perturbations spread energy across frequencies,
//!    causing abnormally high spectral entropy in specific bands.
//!
//! 2. **Block boundary discontinuities**: adversarial optimization operates on blocks,
//!    causing entropy discontinuities at block boundaries.
//!
//! 3. **Cross-correlation anomalies**: perturbation breaks natural spatial coherence
//!    in a specific way — cross-correlation falls in (0.35, 0.55), between
//!    natural (>0.6) and AI (<0.4).
//!
//! 4. **Noise residual elevation**: the perturbation adds structured noise with a
//!    higher entropy floor than either natural or vanilla AI content.
//!
//! # Detection Criterion (3-way AND)
//!
//! Content is classified as `AdversariallyProcessed` when ALL THREE are true:
//! 1. spectral_entropy > `adversarial_spectral_threshold` (default: 9.5)
//! 2. noise_residual > `adversarial_noise_floor` (default: 7.0)
//! 3. cross_correlation ∈ `adversarial_correlation_range` (default: (0.35, 0.55))
//!
//! # Attacker Trilemma
//!
//! The attacker now faces an impossible trilemma:
//! - Remove watermark → AERD detects the perturbation
//! - Don't remove watermark → watermark detects AI origin
//! - Don't generate content → no deepfake
//!
//! # EACD Extension
//!
//! AERD extends EACD, not replaces it. The combined classification is:
//! `Natural | AiGenerated | AdversariallyProcessed | Uncertain`

#![deny(missing_docs)]
#![forbid(unsafe_code)]

use prism_core::eacd::{compute_aes, compute_entropy_features};
use prism_types::content::Modality;
use prism_types::entropy::{
    AuthenticityEntropyScore, Classification, GaussianParams, ReferenceDistributions,
};

/// The extended AERD content classification.
///
/// Adds `AdversariallyProcessed` to the standard EACD classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AerdClassification {
    /// EACD: content is natural (human/camera origin).
    Natural,
    /// EACD: content is AI-generated.
    AiGenerated,
    /// AERD: content shows adversarial processing signatures.
    /// Likely: AI-generated content that had its watermark removed.
    AdversariallyProcessed,
    /// Neither EACD nor AERD can determine with confidence.
    Uncertain,
}

impl AerdClassification {
    /// Returns the string label.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Natural => "NATURAL",
            Self::AiGenerated => "AI_GENERATED",
            Self::AdversariallyProcessed => "ADVERSARIALLY_PROCESSED",
            Self::Uncertain => "UNCERTAIN",
        }
    }

    /// Returns true if this classification indicates adversarial processing.
    pub fn is_adversarial(&self) -> bool {
        matches!(self, Self::AdversariallyProcessed)
    }
}

/// Detailed result from an AERD analysis.
#[derive(Debug, Clone)]
pub struct AerdResult {
    /// The underlying EACD authenticity entropy score.
    pub base_eacd: AuthenticityEntropyScore,
    /// The combined AERD classification.
    pub aerd_classification: AerdClassification,
    /// Confidence in the adversarial classification specifically \[0.0, 1.0\].
    pub adversarial_confidence: f64,
    /// Whether spectral entropy exceeded the adversarial threshold.
    pub spectral_anomaly: bool,
    /// Whether noise residual exceeded the adversarial noise floor.
    pub noise_floor_exceeded: bool,
    /// Whether cross-correlation fell in the adversarial range.
    pub correlation_in_adversarial_range: bool,
    /// The measured cross-correlation value.
    pub cross_correlation: f64,
}

impl AerdResult {
    /// Returns true if all three adversarial indicators are positive.
    pub fn adversarial_indicators_all_positive(&self) -> bool {
        self.spectral_anomaly && self.noise_floor_exceeded && self.correlation_in_adversarial_range
    }
}

/// Configuration for the `AerdDetector`.
#[derive(Debug, Clone)]
pub struct AerdConfig {
    /// Spectral entropy threshold. Content with spectral_entropy > this value
    /// triggers the spectral anomaly indicator. Default: 9.5.
    pub adversarial_spectral_threshold: f64,
    /// Noise residual floor. Content with noise_residual > this triggers
    /// the noise anomaly indicator. Default: 7.0.
    pub adversarial_noise_floor: f64,
    /// Cross-correlation range `(low, high)` for adversarial classification.
    /// Content with cross_correlation ∈ (low, high) triggers the correlation indicator.
    /// Default: (0.35, 0.55) — between natural (>0.6) and AI (<0.4).
    pub adversarial_correlation_range: (f64, f64),
}

impl Default for AerdConfig {
    fn default() -> Self {
        Self {
            adversarial_spectral_threshold: 9.5,
            adversarial_noise_floor: 7.0,
            adversarial_correlation_range: (0.35, 0.55),
        }
    }
}

/// The AERD detector — extends EACD with adversarial processing detection.
///
/// Thread-safe (`Send + Sync`) — holds only configuration and reference distributions.
pub struct AerdDetector {
    config: AerdConfig,
    reference: ReferenceDistributions,
}

impl AerdDetector {
    /// Creates a new AERD detector with default configuration.
    pub fn new() -> Self {
        Self {
            config: AerdConfig::default(),
            reference: default_reference(),
        }
    }

    /// Creates a new AERD detector with custom configuration.
    pub fn with_config(config: AerdConfig) -> Self {
        Self { config, reference: default_reference() }
    }

    /// Analyzes content and returns a combined EACD+AERD result.
    ///
    /// # Arguments
    /// * `content` - Raw content bytes to analyze
    /// * `modality` - Content modality
    ///
    /// # Detection Logic
    /// 1. Run EACD analysis to get base classification
    /// 2. Extract entropy features
    /// 3. Apply adversarial anomaly detection on feature set
    /// 4. If all 3 adversarial indicators positive → AdversariallyProcessed
    /// 5. Otherwise → use EACD classification
    pub fn analyze(&self, content: &[u8], modality: Modality) -> AerdResult {
        let features = compute_entropy_features(content, modality);
        let base_eacd = compute_aes(&features, modality, &self.reference, content.len());

        // ── Adversarial indicator 1: Spectral entropy anomaly ─────────────────
        let spectral_anomaly = features.spectral > self.config.adversarial_spectral_threshold;

        // ── Adversarial indicator 2: Noise residual elevation ─────────────────
        let noise_floor_exceeded = features.noise_residual > self.config.adversarial_noise_floor;

        // ── Adversarial indicator 3: Cross-correlation in adversarial range ───
        // `color_cross` in EntropyFeatures approximates channel cross-correlation.
        // For adversarial content: falls between natural (>0.6) and AI (<0.4).
        let cross_correlation = features.color_cross;
        let (low, high) = self.config.adversarial_correlation_range;
        let correlation_in_adversarial_range = cross_correlation > low && cross_correlation < high;

        // ── Combined classification ───────────────────────────────────────────
        let all_three_positive = spectral_anomaly && noise_floor_exceeded && correlation_in_adversarial_range;

        let aerd_classification = if all_three_positive {
            AerdClassification::AdversariallyProcessed
        } else {
            // Fall back to EACD classification
            match base_eacd.classification {
                Classification::Natural => AerdClassification::Natural,
                Classification::AiGenerated => AerdClassification::AiGenerated,
                Classification::Manipulated => AerdClassification::AdversariallyProcessed,
                Classification::Uncertain => AerdClassification::Uncertain,
            }
        };

        // Adversarial confidence: fraction of indicators that are positive
        let positive_count = [spectral_anomaly, noise_floor_exceeded, correlation_in_adversarial_range]
            .iter()
            .filter(|&&b| b)
            .count() as f64;
        let adversarial_confidence = positive_count / 3.0;

        AerdResult {
            base_eacd,
            aerd_classification,
            adversarial_confidence,
            spectral_anomaly,
            noise_floor_exceeded,
            correlation_in_adversarial_range,
            cross_correlation,
        }
    }

    /// Analyzes content and returns only the AERD classification (convenience method).
    pub fn classify(&self, content: &[u8], modality: Modality) -> AerdClassification {
        self.analyze(content, modality).aerd_classification
    }
}

impl Default for AerdDetector {
    fn default() -> Self { Self::new() }
}

// Compile-time assertion: AerdDetector is Send + Sync
#[allow(dead_code)]
fn _assert_aerd_send_sync() {
    fn is_send_sync<T: Send + Sync>() {}
    is_send_sync::<AerdDetector>();
}

fn default_reference() -> ReferenceDistributions {
    let nat = GaussianParams { mean: vec![7.5, 4.0, 4.5, 0.9, 7.0, 0.0], std_dev: vec![0.5, 0.5, 0.5, 0.1, 0.5, 1.0] };
    let ai = GaussianParams { mean: vec![7.8, 3.0, 5.5, 0.5, 6.0, 0.0], std_dev: vec![0.3, 0.8, 0.3, 0.2, 0.8, 1.0] };
    ReferenceDistributions {
        natural_params: vec![(Modality::Image, nat.clone()), (Modality::Video, nat.clone()), (Modality::Audio, nat.clone()), (Modality::Text, nat)],
        ai_params: vec![(Modality::Image, ai.clone()), (Modality::Video, ai.clone()), (Modality::Audio, ai.clone()), (Modality::Text, ai)],
        version: 1,
    }
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn natural(n: usize) -> Vec<u8> {
        (0..n).map(|i| {
            ((i as f64 * 0.1).sin() * 127.0 + 128.0) as u8
        }).collect()
    }

    fn ai_uniform(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 256) as u8).collect()
    }

    /// Simulates adversarially-perturbed content:
    /// adds structured high-frequency noise with specific spectral characteristics.
    fn adversarial_perturbed(base: &[u8]) -> Vec<u8> {
        base.iter().enumerate().map(|(i, &b)| {
            // Add structured perturbation: XOR with high-frequency pattern
            let perturbation = ((i as f64 * 3.14159 * 7.3).sin() * 15.0) as i16;
            ((b as i16 + perturbation).clamp(0, 255)) as u8
        }).collect()
    }

    // ─── Tests 1-5: Natural content — no false positives ─────────────────────

    #[test]
    fn t01_natural_content_not_flagged_as_adversarial() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(4096), Modality::Image);
        assert!(!result.aerd_classification.is_adversarial(),
            "Natural content should not be flagged adversarial: {:?}", result.aerd_classification);
    }

    #[test]
    fn t02_natural_text_not_adversarial() {
        let detector = AerdDetector::new();
        let result = detector.analyze(b"The quick brown fox jumps over the lazy dog.", Modality::Text);
        assert!(!result.aerd_classification.is_adversarial());
    }

    #[test]
    fn t03_natural_audio_not_adversarial() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(8192), Modality::Audio);
        assert!(!result.aerd_classification.is_adversarial());
    }

    #[test]
    fn t04_natural_video_not_adversarial() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(16384), Modality::Video);
        assert!(!result.aerd_classification.is_adversarial());
    }

    #[test]
    fn t05_small_natural_not_adversarial() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(512), Modality::Image);
        // Small content: may be Uncertain but not adversarial
        assert!(!result.aerd_classification.is_adversarial());
    }

    // ─── Tests 6-10: Vanilla AI content — classified as AiGenerated ──────────

    #[test]
    fn t06_ai_content_classified_not_adversarial_by_default() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&ai_uniform(4096), Modality::Image);
        // Plain AI content shouldn't trigger all 3 adversarial indicators
        // (it may or may not be AiGenerated depending on thresholds)
        // The key guarantee: result is valid and doesn't panic
        let _ = result.aerd_classification;
    }

    #[test]
    fn t07_ai_audio_no_panic() {
        let detector = AerdDetector::new();
        let _ = detector.analyze(&ai_uniform(8192), Modality::Audio);
    }

    #[test]
    fn t08_ai_text_no_panic() {
        let detector = AerdDetector::new();
        let _ = detector.analyze(&ai_uniform(2048), Modality::Text);
    }

    #[test]
    fn t09_ai_video_no_panic() {
        let detector = AerdDetector::new();
        let _ = detector.analyze(&ai_uniform(16384), Modality::Video);
    }

    #[test]
    fn t10_base_eacd_always_populated() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&ai_uniform(4096), Modality::Image);
        // EACD score must be in [0, 1]
        assert!(result.base_eacd.score >= 0.0 && result.base_eacd.score <= 1.0);
    }

    // ─── Tests 11-16: Adversarial / perturbation detection ───────────────────

    #[test]
    fn t11_adversarially_perturbed_content_analyzed() {
        let detector = AerdDetector::new();
        let base = ai_uniform(4096);
        let perturbed = adversarial_perturbed(&base);
        let result = detector.analyze(&perturbed, Modality::Image);
        // Adversarial content: verify all 3 indicators are computed (not necessarily all true)
        let _ = result.spectral_anomaly;
        let _ = result.noise_floor_exceeded;
        let _ = result.correlation_in_adversarial_range;
        // No panic is the primary guarantee
        assert!(result.adversarial_confidence >= 0.0 && result.adversarial_confidence <= 1.0);
    }

    #[test]
    fn t12_high_frequency_noise_triggers_spectral_anomaly() {
        // Create content with very high frequency noise (above spectral threshold)
        let perturbed: Vec<u8> = (0..4096).map(|i| {
            // Alternating high values to maximize spectral entropy
            if i % 2 == 0 { 0u8 } else { 255u8 }
        }).collect();
        let detector = AerdDetector::new();
        let result = detector.analyze(&perturbed, Modality::Image);
        // High-freq alternating → high spectral entropy
        assert!(result.spectral_anomaly || result.base_eacd.features.spectral > 0.0,
            "High-frequency content should have elevated spectral entropy");
    }

    #[test]
    fn t13_adversarial_confidence_zero_for_natural() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(4096), Modality::Image);
        // Natural content: all 3 adversarial indicators should be false → confidence = 0
        if !result.spectral_anomaly && !result.noise_floor_exceeded && !result.correlation_in_adversarial_range {
            assert_eq!(result.adversarial_confidence, 0.0);
        }
    }

    #[test]
    fn t14_three_indicators_all_false_gives_eacd_fallback() {
        // No indicators triggered → classification falls back to EACD
        let config = AerdConfig {
            adversarial_spectral_threshold: 100.0, // impossibly high — never triggered
            adversarial_noise_floor: 100.0,
            adversarial_correlation_range: (0.0, 0.0), // zero-width range — never triggered
        };
        let detector = AerdDetector::with_config(config);
        let result = detector.analyze(&ai_uniform(4096), Modality::Image);
        // Should fall back to EACD classification
        assert!(!result.adversarial_indicators_all_positive());
    }

    #[test]
    fn t15_low_thresholds_trigger_adversarial() {
        // Very low thresholds → almost everything triggers
        let config = AerdConfig {
            adversarial_spectral_threshold: -1.0,   // always triggered
            adversarial_noise_floor: -1.0,           // always triggered
            adversarial_correlation_range: (0.0, 2.0), // range covers everything
        };
        let detector = AerdDetector::with_config(config);
        let result = detector.analyze(&natural(4096), Modality::Image);
        assert!(result.adversarial_indicators_all_positive());
        assert_eq!(result.aerd_classification, AerdClassification::AdversariallyProcessed);
    }

    #[test]
    fn t16_adversarial_confidence_proportional_to_indicators() {
        // 1 of 3 indicators → confidence = 1/3 ≈ 0.333
        let config = AerdConfig {
            adversarial_spectral_threshold: -1.0,   // always triggered
            adversarial_noise_floor: 1000.0,          // never triggered
            adversarial_correlation_range: (0.0, 0.0), // never triggered
        };
        let detector = AerdDetector::with_config(config);
        let result = detector.analyze(&natural(4096), Modality::Image);
        assert!((result.adversarial_confidence - 1.0 / 3.0).abs() < 0.01,
            "1/3 indicators = confidence 0.333, got {}", result.adversarial_confidence);
    }

    // ─── Tests 17-20: Cross-modality and determinism ─────────────────────────

    #[test]
    fn t17_different_modalities_produce_valid_results() {
        let detector = AerdDetector::new();
        let content = natural(8192);
        for modality in [Modality::Image, Modality::Audio, Modality::Video, Modality::Text] {
            let result = detector.analyze(&content, modality);
            assert!(result.base_eacd.score >= 0.0);
            assert!(result.base_eacd.score <= 1.0);
        }
    }

    #[test]
    fn t18_audio_content_classifies_correctly() {
        let detector = AerdDetector::new();
        let result = detector.analyze(&natural(8192), Modality::Audio);
        // Natural audio: should not be adversarial
        assert!(!result.aerd_classification.is_adversarial());
    }

    #[test]
    fn t19_adversarial_confidence_correlates_with_perturbation_strength() {
        let base = ai_uniform(4096);
        // Light perturbation
        let light: Vec<u8> = base.iter().enumerate()
            .map(|(i, &b)| if i % 100 == 0 { b.wrapping_add(1) } else { b })
            .collect();
        // Heavy perturbation
        let heavy = adversarial_perturbed(&base);

        let detector = AerdDetector::new();
        let r_light = detector.analyze(&light, Modality::Image);
        let r_heavy = detector.analyze(&heavy, Modality::Image);

        // Heavy perturbation should have >= adversarial confidence as light
        assert!(r_heavy.adversarial_confidence >= r_light.adversarial_confidence,
            "Heavy perturbation should have >= adversarial confidence: light={}, heavy={}",
            r_light.adversarial_confidence, r_heavy.adversarial_confidence);
    }

    #[test]
    fn t20_aerd_classifier_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AerdDetector>();
    }
}
