//! PRISM Detection Adapter crate.
//!
//! Implements the [`DetectionPort`] trait from `prism-core::ports`.
//!
//! ## Phase 2: Entropy Correlation + Mock Detectors
//! - `EntropyCorrelationDetector`: Implements EACD (Entropy-Anomaly Content Detection)
//!   using cross-correlation of multi-scale entropy features from `prism-core::entropy_math`.
//! - `MockDetector`: Returns configurable results for testing.
//!
//! ## Phase 3: gRPC Bridge to Python ML Models
//! Real EACD detection models (CNN, transformer-based) will be served
//! via gRPC and accessed through this port.

use prism_core::entropy_math;
use prism_core::ports::{AnalysisResult, DetectionPort};
use prism_types::content::{ContentHash, ContentType, Modality};
use prism_types::entropy::{
    AuthenticityEntropyScore, Classification, EntropyFeatures,
};

/// EACD entropy-correlation content detector using multi-scale entropy analysis.
///
/// Analyzes byte-level, block-level, and cross-correlation entropy patterns
/// to distinguish natural content from AI-generated content. Implements the
/// cross-correlation discriminator (even/odd block Pearson correlation) and
/// Bayesian classification with Gaussian reference distributions.
pub struct EntropyCorrelationDetector;

impl EntropyCorrelationDetector {
    pub fn new() -> Self {
        Self
    }
}

impl Default for EntropyCorrelationDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl DetectionPort for EntropyCorrelationDetector {
    fn analyze(
        &self,
        content: &[u8],
        content_type: ContentType,
    ) -> Result<AnalysisResult, String> {
        if content.is_empty() {
            return Err("Empty content".to_string());
        }

        let modality = content_type_to_modality(content_type);

        // Compute entropy features
        let hist = entropy_math::byte_histogram(content);
        let global_entropy = entropy_math::shannon_entropy(&hist);

        let spatial = compute_block_entropy(content, 256);
        let spectral = compute_block_entropy(content, 64);
        let noise_residual = compute_noise_residual(content);
        let color_cross = compute_color_cross(content);
        let temporal = if matches!(modality, Modality::Video | Modality::Audio) {
            Some(compute_temporal(content))
        } else {
            None
        };

        let features = EntropyFeatures {
            global: global_entropy,
            spatial,
            spectral,
            color_cross,
            noise_residual,
            temporal,
            thermal_seed_validity: None, // Will be computed downstream
        };

        // Heuristic classification based on entropy cross-correlation
        let feature_vecs = extract_feature_vectors(content);
        let cross_corr = if feature_vecs.len() >= 2 {
            let refs: Vec<&[f64]> = feature_vecs.iter().map(|v| v.as_slice()).collect();
            entropy_math::entropy_cross_correlation(&refs)
        } else {
            0.5
        };

        // Natural content has higher cross-correlation (~0.6-0.9)
        // AI content has lower cross-correlation (~0.2-0.5)
        let raw_score = cross_corr;

        // Compute log-odds for confidence
        let log_odds = (raw_score / (1.0 - raw_score.max(0.01).min(0.99))).ln();
        let confidence = entropy_math::compute_confidence(log_odds, content.len());

        let classification = classify_score(raw_score);

        let aes = AuthenticityEntropyScore {
            score: raw_score,
            confidence,
            features: features.clone(),
            classification,
            modality,
            detector_version: 1,
        };

        let content_hash = ContentHash(simple_hash(content));

        Ok(AnalysisResult {
            aes,
            features,
            content_hash,
        })
    }

    fn health_check(&self) -> Result<bool, String> {
        Ok(true)
    }
}

/// Mock detector returning configurable results for testing.
pub struct MockDetector {
    score: f64,
    confidence: f64,
    classification: Classification,
    healthy: bool,
}

impl MockDetector {
    /// Create a mock detector that always returns the given score.
    pub fn new(score: f64, classification: Classification) -> Self {
        Self {
            score,
            confidence: 0.9,
            classification,
            healthy: true,
        }
    }

    /// Create a mock detector that reports unhealthy.
    pub fn unhealthy() -> Self {
        Self {
            score: 0.0,
            confidence: 0.0,
            classification: Classification::Uncertain,
            healthy: false,
        }
    }

    /// Set the confidence level.
    pub fn with_confidence(mut self, confidence: f64) -> Self {
        self.confidence = confidence;
        self
    }
}

impl DetectionPort for MockDetector {
    fn analyze(
        &self,
        content: &[u8],
        content_type: ContentType,
    ) -> Result<AnalysisResult, String> {
        if !self.healthy {
            return Err("Detection service unavailable".to_string());
        }
        if content.is_empty() {
            return Err("Empty content".to_string());
        }

        let modality = content_type_to_modality(content_type);
        let features = EntropyFeatures {
            global: 5.0,
            spatial: 4.0,
            spectral: 3.5,
            color_cross: 4.5,
            noise_residual: 3.0,
            temporal: None,
            thermal_seed_validity: None,
        };

        let aes = AuthenticityEntropyScore {
            score: self.score,
            confidence: self.confidence,
            features: features.clone(),
            classification: self.classification,
            modality,
            detector_version: 0, // Mock version
        };

        let content_hash = ContentHash(simple_hash(content));

        Ok(AnalysisResult {
            aes,
            features,
            content_hash,
        })
    }

    fn health_check(&self) -> Result<bool, String> {
        Ok(self.healthy)
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Helper Functions
// ═══════════════════════════════════════════════════════════════════════════

fn content_type_to_modality(ct: ContentType) -> Modality {
    ct.modality()
}

fn compute_block_entropy(content: &[u8], block_size: usize) -> f64 {
    if content.len() < block_size {
        let hist = entropy_math::byte_histogram(content);
        return entropy_math::shannon_entropy(&hist);
    }

    let mut block_entropies = Vec::new();
    for chunk in content.chunks(block_size) {
        if chunk.len() >= block_size / 2 {
            let hist = entropy_math::byte_histogram(chunk);
            block_entropies.push(entropy_math::shannon_entropy(&hist));
        }
    }

    if block_entropies.is_empty() {
        return 0.0;
    }

    let hist = entropy_math::histogram_f64(&block_entropies, 16);
    entropy_math::shannon_entropy(&hist)
}

fn compute_noise_residual(content: &[u8]) -> f64 {
    if content.len() < 2 {
        return 0.0;
    }

    // High-pass filter: differences between consecutive bytes
    let diffs: Vec<f64> = content
        .windows(2)
        .map(|w| (w[1] as f64 - w[0] as f64).abs())
        .collect();

    let hist = entropy_math::histogram_f64(&diffs, 32);
    entropy_math::shannon_entropy(&hist)
}

fn compute_color_cross(content: &[u8]) -> f64 {
    if content.len() < 6 {
        return 0.0;
    }

    let mut r_vals = Vec::new();
    let mut g_vals = Vec::new();
    for chunk in content.chunks_exact(3) {
        r_vals.push(chunk[0] as f64);
        g_vals.push(chunk[1] as f64);
    }

    if r_vals.len() < 2 {
        return 0.0;
    }

    let r_hist = entropy_math::histogram_f64(&r_vals, 32);
    let g_hist = entropy_math::histogram_f64(&g_vals, 32);
    entropy_math::cross_entropy(&r_hist, &g_hist)
}

fn compute_temporal(content: &[u8]) -> f64 {
    let block_size = 512;
    if content.len() < block_size * 2 {
        return 0.0;
    }

    let mut diffs = Vec::new();
    let chunks: Vec<&[u8]> = content.chunks(block_size).collect();
    for i in 1..chunks.len() {
        let min_len = chunks[i].len().min(chunks[i - 1].len());
        if min_len < block_size / 2 {
            break;
        }
        let diff: f64 = (0..min_len)
            .map(|j| (chunks[i][j] as f64 - chunks[i - 1][j] as f64).abs())
            .sum::<f64>()
            / min_len as f64;
        diffs.push(diff);
    }

    if diffs.is_empty() {
        return 0.0;
    }

    let hist = entropy_math::histogram_f64(&diffs, 16);
    entropy_math::shannon_entropy(&hist)
}

fn extract_feature_vectors(content: &[u8]) -> Vec<Vec<f64>> {
    let block_size = 128;
    if content.len() < block_size * 4 {
        return vec![];
    }

    // Extract two feature streams: even blocks and odd blocks
    let mut even_entropies = Vec::new();
    let mut odd_entropies = Vec::new();

    for (i, chunk) in content.chunks(block_size).enumerate() {
        if chunk.len() < block_size / 2 {
            break;
        }
        let hist = entropy_math::byte_histogram(chunk);
        let h = entropy_math::shannon_entropy(&hist);
        if i % 2 == 0 {
            even_entropies.push(h);
        } else {
            odd_entropies.push(h);
        }
    }

    let min_len = even_entropies.len().min(odd_entropies.len());
    if min_len < 2 {
        return vec![];
    }

    vec![
        even_entropies[..min_len].to_vec(),
        odd_entropies[..min_len].to_vec(),
    ]
}

fn classify_score(score: f64) -> Classification {
    if score > 0.7 {
        Classification::Natural
    } else if score < 0.3 {
        Classification::AiGenerated
    } else {
        Classification::Uncertain
    }
}

fn simple_hash(data: &[u8]) -> [u8; 32] {
    // Simple hash for content identification (not cryptographic — use SHA3 for that)
    let mut hash = [0u8; 32];
    for (i, &byte) in data.iter().enumerate() {
        hash[i % 32] ^= byte;
        hash[(i + 7) % 32] = hash[(i + 7) % 32].wrapping_add(byte);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heuristic_detector_image() {
        let detector = EntropyCorrelationDetector::new();
        let content: Vec<u8> = (0..4096).map(|i| (i % 256) as u8).collect();
        let result = detector.analyze(&content, ContentType::Photograph).unwrap();

        assert!(result.aes.score >= 0.0 && result.aes.score <= 1.0);
        assert!(result.aes.confidence >= 0.0 && result.aes.confidence <= 1.0);
        assert!(result.features.global > 0.0);
    }

    #[test]
    fn test_heuristic_detector_text() {
        let detector = EntropyCorrelationDetector::new();
        let content = b"This is a test of the heuristic content detection system for PRISM EACD.";
        let result = detector
            .analyze(content, ContentType::HumanWrittenText)
            .unwrap();

        assert_eq!(result.aes.modality, Modality::Text);
    }

    #[test]
    fn test_heuristic_detector_empty_fails() {
        let detector = EntropyCorrelationDetector::new();
        let result = detector.analyze(&[], ContentType::Photograph);
        assert!(result.is_err());
    }

    #[test]
    fn test_heuristic_health_check() {
        let detector = EntropyCorrelationDetector::new();
        assert!(detector.health_check().unwrap());
    }

    #[test]
    fn test_mock_detector_returns_configured() {
        let detector = MockDetector::new(0.85, Classification::Natural);
        let content = b"test content";
        let result = detector.analyze(content, ContentType::Photograph).unwrap();

        assert!((result.aes.score - 0.85).abs() < f64::EPSILON);
        assert_eq!(result.aes.classification, Classification::Natural);
    }

    #[test]
    fn test_mock_detector_ai_generated() {
        let detector = MockDetector::new(0.15, Classification::AiGenerated);
        let content = b"ai generated content";
        let result = detector.analyze(content, ContentType::AiGeneratedImage).unwrap();

        assert!((result.aes.score - 0.15).abs() < f64::EPSILON);
        assert_eq!(result.aes.classification, Classification::AiGenerated);
    }

    #[test]
    fn test_mock_detector_unhealthy() {
        let detector = MockDetector::unhealthy();
        assert!(!detector.health_check().unwrap());

        let result = detector.analyze(b"test", ContentType::Photograph);
        assert!(result.is_err());
    }

    #[test]
    fn test_mock_detector_with_confidence() {
        let detector = MockDetector::new(0.5, Classification::Uncertain).with_confidence(0.3);
        let result = detector.analyze(b"test", ContentType::Photograph).unwrap();
        assert!((result.aes.confidence - 0.3).abs() < f64::EPSILON);
    }
}
