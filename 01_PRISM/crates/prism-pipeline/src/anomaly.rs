//! Phase 3 — Anomaly Detection (EACD).
//!
//! Performs entropy-anomaly content detection using the existing
//! `prism_core::eacd` Bayesian classifier and `prism_detection::EntropyCorrelationDetector`.

use crate::ingest::NormalizedContent;
use prism_core::eacd;
use prism_core::ports::DetectionPort;
use prism_detection::EntropyCorrelationDetector;
use prism_types::content::Modality;
use prism_types::entropy::{
    AuthenticityEntropyScore, Classification, EntropyFeatures, GaussianParams,
    ReferenceDistributions,
};

/// Anomaly detection report.
#[derive(Clone, Debug)]
pub struct AnomalyReport {
    /// Overall anomaly score (0.0 = normal, 1.0 = highly anomalous)
    pub anomaly_score: f64,
    /// Classification result
    pub classification: Classification,
    /// Confidence in classification
    pub confidence: f64,
    /// Detailed entropy features
    pub features: EntropyFeatures,
    /// Anomaly flags
    pub flags: Vec<AnomalyFlag>,
    /// Raw AES from EACD
    pub aes: AuthenticityEntropyScore,
}

/// Specific anomaly flags detected.
#[derive(Clone, Debug, PartialEq)]
pub enum AnomalyFlag {
    /// Byte entropy unusually low (< 3.0 bits)
    LowEntropy,
    /// Byte entropy unusually high (> 7.9 bits, near random)
    HighEntropy,
    /// Noise residual pattern is irregular
    IrregularNoisePattern,
    /// Cross-correlation between scales is abnormally low
    LowScaleCorrelation,
    /// Spectral entropy outside normal bounds
    AbnormalSpectralEntropy,
    /// Content classified as AI-generated
    AiGeneratedSignal,
    /// Thermal seed validity failed (synthetic imaging detected)  
    ThermalSeedInvalid,
}

impl std::fmt::Display for AnomalyFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnomalyFlag::LowEntropy => write!(f, "LOW_ENTROPY"),
            AnomalyFlag::HighEntropy => write!(f, "HIGH_ENTROPY"),
            AnomalyFlag::IrregularNoisePattern => write!(f, "IRREGULAR_NOISE"),
            AnomalyFlag::LowScaleCorrelation => write!(f, "LOW_SCALE_CORRELATION"),
            AnomalyFlag::AbnormalSpectralEntropy => write!(f, "ABNORMAL_SPECTRAL"),
            AnomalyFlag::AiGeneratedSignal => write!(f, "AI_GENERATED_SIGNAL"),
            AnomalyFlag::ThermalSeedInvalid => write!(f, "THERMAL_SEED_INVALID"),
        }
    }
}

/// Errors during anomaly detection.
#[derive(Clone, Debug)]
pub enum AnomalyError {
    DetectionFailed(String),
    EmptyContent,
}

impl std::fmt::Display for AnomalyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnomalyError::DetectionFailed(e) => write!(f, "Detection failed: {}", e),
            AnomalyError::EmptyContent => write!(f, "Content is empty"),
        }
    }
}

/// Run anomaly detection on normalized content.
///
/// Uses both the EACD Bayesian classifier (with reference distributions)
/// and the EntropyCorrelationDetector for multi-scale analysis.
pub fn detect_anomaly(content: &NormalizedContent) -> Result<AnomalyReport, AnomalyError> {
    if content.content_bytes.is_empty() {
        return Err(AnomalyError::EmptyContent);
    }

    // Phase A: EACD entropy feature extraction
    let features = eacd::compute_entropy_features(&content.content_bytes, content.modality);

    // Phase B: Bayesian classification with reference distributions
    let reference = default_reference_distributions();
    let aes = eacd::compute_aes(
        &features,
        content.modality,
        &reference,
        content.size,
    );

    // Phase C: Detection adapter analysis
    let detector = EntropyCorrelationDetector::new();
    let detection_result = detector
        .analyze(&content.content_bytes, content.content_type)
        .map_err(|e| AnomalyError::DetectionFailed(e))?;

    // Combine scores: use the detector's cross-correlation score
    // and the EACD Bayesian score for a combined anomaly assessment
    let detector_score = detection_result.aes.score;

    // Anomaly score: lower AES = more anomalous
    // We invert: anomaly_score = 1.0 - average(bayesian, detector)  
    let combined_aes = (aes.score + detector_score) / 2.0;
    let anomaly_score = 1.0 - combined_aes;

    // Generate flags based on features
    let flags = compute_flags(&features, &aes);

    let classification = if anomaly_score > 0.6 {
        Classification::AiGenerated
    } else if anomaly_score < 0.3 {
        Classification::Natural
    } else {
        Classification::Uncertain
    };

    Ok(AnomalyReport {
        anomaly_score,
        classification,
        confidence: aes.confidence,
        features,
        flags,
        aes,
    })
}

/// Compute anomaly flags from entropy features.
fn compute_flags(
    features: &EntropyFeatures,
    aes: &AuthenticityEntropyScore,
) -> Vec<AnomalyFlag> {
    let mut flags = Vec::new();

    // Low entropy: content has very little information
    if features.global < 3.0 {
        flags.push(AnomalyFlag::LowEntropy);
    }

    // High entropy: near-random, suspicious for structured content
    if features.global > 7.9 {
        flags.push(AnomalyFlag::HighEntropy);
    }

    // Irregular noise pattern
    if features.noise_residual < 1.0 || features.noise_residual > 7.5 {
        flags.push(AnomalyFlag::IrregularNoisePattern);
    }

    // Low scale correlation (spectral vs spatial divergence)
    if (features.spectral - features.spatial).abs() > 4.0 {
        flags.push(AnomalyFlag::LowScaleCorrelation);
    }

    // Abnormal spectral entropy
    if features.spectral > 14.0 || features.spectral < 1.0 {
        flags.push(AnomalyFlag::AbnormalSpectralEntropy);
    }

    // AI-generated signal from Bayesian classifier
    if aes.classification == Classification::AiGenerated {
        flags.push(AnomalyFlag::AiGeneratedSignal);
    }

    // Thermal seed validity check
    if let Some(thermal) = features.thermal_seed_validity {
        if thermal < 0.5 {
            flags.push(AnomalyFlag::ThermalSeedInvalid);
        }
    }

    flags
}

/// Default reference distributions for EACD classification.
///
/// These represent calibrated models of natural vs AI content entropy profiles.
pub fn default_reference_distributions() -> ReferenceDistributions {
    let natural_image = GaussianParams {
        mean: vec![7.5, 4.0, 4.5, 0.9, 7.0, 0.0, 1.0],
        std_dev: vec![0.5, 0.5, 0.5, 0.1, 0.5, 1.0, 0.0],
    };
    let ai_image = GaussianParams {
        mean: vec![7.8, 3.0, 5.5, 0.5, 6.0, 0.0, 0.0],
        std_dev: vec![0.3, 0.8, 0.3, 0.2, 0.8, 1.0, 0.0],
    };
    let natural_text = GaussianParams {
        mean: vec![4.5, 3.0, 9.0, 0.0, 5.0, 0.0, 0.0],
        std_dev: vec![0.5, 0.5, 0.5, 1.0, 0.5, 1.0, 0.0],
    };
    let ai_text = GaussianParams {
        mean: vec![4.8, 3.5, 10.0, 0.0, 4.5, 0.0, 0.0],
        std_dev: vec![0.2, 0.3, 0.3, 1.0, 0.3, 1.0, 0.0],
    };
    let natural_video = GaussianParams {
        mean: vec![7.5, 4.0, 4.5, 0.9, 7.0, 3.0, 0.0],
        std_dev: vec![0.5, 0.5, 0.5, 0.1, 0.5, 0.5, 0.0],
    };
    let ai_video = GaussianParams {
        mean: vec![7.8, 3.0, 5.5, 0.5, 6.0, 2.0, 0.0],
        std_dev: vec![0.3, 0.8, 0.3, 0.2, 0.8, 0.8, 0.0],
    };
    let natural_audio = GaussianParams {
        mean: vec![6.0, 3.5, 5.0, 0.0, 5.5, 3.0, 0.0],
        std_dev: vec![0.5, 0.5, 0.5, 1.0, 0.5, 0.5, 0.0],
    };
    let ai_audio = GaussianParams {
        mean: vec![6.5, 3.0, 6.0, 0.0, 5.0, 2.0, 0.0],
        std_dev: vec![0.3, 0.8, 0.3, 1.0, 0.8, 0.8, 0.0],
    };

    ReferenceDistributions {
        natural_params: vec![
            (Modality::Image, natural_image),
            (Modality::Text, natural_text),
            (Modality::Video, natural_video),
            (Modality::Audio, natural_audio),
        ],
        ai_params: vec![
            (Modality::Image, ai_image),
            (Modality::Text, ai_text),
            (Modality::Video, ai_video),
            (Modality::Audio, ai_audio),
        ],
        version: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest;

    #[test]
    fn test_detect_anomaly_text() {
        let content = ingest::ingest_text(
            "The quick brown fox jumps over the lazy dog. \
             This is a natural language text with normal entropy patterns.",
        )
        .unwrap();
        let report = detect_anomaly(&content).unwrap();

        assert!(report.anomaly_score >= 0.0 && report.anomaly_score <= 1.0);
        assert!(report.confidence >= 0.0 && report.confidence <= 1.0);
        assert!(report.features.global > 0.0);
    }

    #[test]
    fn test_detect_anomaly_binary() {
        let data: Vec<u8> = (0..4096).map(|i| (i % 256) as u8).collect();
        let content =
            ingest::ingest_bytes(data, prism_types::content::ContentType::Photograph).unwrap();
        let report = detect_anomaly(&content).unwrap();

        assert!(report.anomaly_score >= 0.0 && report.anomaly_score <= 1.0);
    }

    #[test]
    fn test_flags_low_entropy() {
        // Constant data → very low entropy → should flag
        let data = vec![42u8; 4096];
        let content =
            ingest::ingest_bytes(data, prism_types::content::ContentType::Photograph).unwrap();
        let report = detect_anomaly(&content).unwrap();

        assert!(
            report.flags.contains(&AnomalyFlag::LowEntropy),
            "constant data should trigger LowEntropy flag, flags: {:?}",
            report.flags
        );
    }

    #[test]
    fn test_anomaly_score_different_for_different_content() {
        let text_content = ingest::ingest_text(
            "Natural language text with varied vocabulary and structure. \
             It contains multiple sentences with different words.",
        )
        .unwrap();
        let uniform_data: Vec<u8> = (0..=255).cycle().take(4096).collect();
        let uniform_content =
            ingest::ingest_bytes(uniform_data, prism_types::content::ContentType::Photograph)
                .unwrap();

        let text_report = detect_anomaly(&text_content).unwrap();
        let uniform_report = detect_anomaly(&uniform_content).unwrap();

        // The anomaly scores should differ for very different content
        assert!(
            (text_report.anomaly_score - uniform_report.anomaly_score).abs() > 0.01,
            "different content should have different anomaly scores: text={}, uniform={}",
            text_report.anomaly_score,
            uniform_report.anomaly_score
        );
    }
}
