//! Entropy measurement types for PRISM EACD mechanism.
//!
//! Information-theoretic structures for content authenticity analysis.
//! The entropy profile captures multi-scale entropy measurements that
//! distinguish natural content from AI-generated content.

use crate::content::Modality;

/// Entropy profile of content at creation time (embedded in CAPE certificates).
///
/// Captures the information-theoretic fingerprint of the generation process.
/// Natural content (camera, microphone) and AI content (diffusion, GAN, LLM)
/// have fundamentally different entropy profiles.
#[derive(Clone, Debug, PartialEq)]
pub struct EntropyProfile {
    /// Shannon entropy of output bytes: H(content)
    pub output_entropy: f64,
    /// Frequency domain entropy
    pub spectral_entropy: f64,
    /// Block-level spatial entropy (images/video only)
    pub spatial_entropy: Option<f64>,
    /// Temporal entropy (video/audio only)
    pub temporal_entropy: Option<f64>,
    /// High-frequency noise residual entropy
    pub noise_residual_entropy: f64,
    /// Inter-channel entropy correlation (images only)
    pub color_cross_entropy: Option<f64>,
    /// Token distribution entropy (text only)
    pub token_entropy: Option<f64>,
    /// Entropy bounds of the generation process: (H_min, H_max)
    pub process_entropy_bounds: (f64, f64),
}

/// Multi-scale entropy features computed during content analysis.
///
/// These are the raw features extracted by EACD before classification.
/// Cross-correlation between these features is the key discriminator.
#[derive(Clone, Debug, PartialEq)]
pub struct EntropyFeatures {
    /// Global byte-level entropy
    pub global: f64,
    /// Block-level spatial entropy
    pub spatial: f64,
    /// DCT/FFT frequency domain entropy
    pub spectral: f64,
    /// Inter-channel cross-entropy (color channels, frequency bands)
    pub color_cross: f64,
    /// High-frequency noise residual entropy
    pub noise_residual: f64,
    /// Temporal entropy (None for images/text)
    pub temporal: Option<f64>,
    /// Thermal noise seed validity (Phase 1 thermodynamic sieve)
    /// 1.0 = unbroken thermal seed, 0.0 = shattered seed, None = not present
    pub thermal_seed_validity: Option<f64>,
}

impl EntropyFeatures {
    /// Converts features to a fixed-size vector for statistical analysis.
    ///
    /// Temporal entropy defaults to 0.0 if not applicable.
    pub fn to_vector(&self) -> Vec<f64> {
        vec![
            self.global,
            self.spatial,
            self.spectral,
            self.color_cross,
            self.noise_residual,
            self.temporal.unwrap_or(0.0),
            self.thermal_seed_validity.unwrap_or(0.0),
        ]
    }

    /// Number of features in the vector representation.
    pub const FEATURE_COUNT: usize = 7;
}

/// Classification result from EACD entropy analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Classification {
    /// Score > 0.7 — likely human/camera/microphone origin
    Natural,
    /// Score < 0.3 — likely AI-generated
    AiGenerated,
    /// 0.3 <= score <= 0.7 — cannot determine with confidence
    Uncertain,
    /// Natural base with AI modifications detected
    Manipulated,
}

/// Authenticity Entropy Score — the primary EACD output.
///
/// Combines multi-scale entropy features into a single [0,1] score
/// using Bayesian classification against reference distributions.
#[derive(Clone, Debug, PartialEq)]
pub struct AuthenticityEntropyScore {
    /// Authenticity score in [0, 1]. 1 = certainly natural, 0 = certainly AI.
    pub score: f64,
    /// Confidence in the score in [0, 1]. Higher = more certain.
    pub confidence: f64,
    /// Raw entropy features used to compute the score.
    pub features: EntropyFeatures,
    /// Classification derived from score and thresholds.
    pub classification: Classification,
    /// Content modality that was analyzed.
    pub modality: Modality,
    /// Version of the detection algorithm.
    pub detector_version: u32,
}

/// Parameters for a Gaussian reference distribution (one modality, one class).
///
/// Used by EACD to compute log-likelihoods for Bayesian classification.
#[derive(Clone, Debug, PartialEq)]
pub struct GaussianParams {
    /// Mean vector (one per entropy feature)
    pub mean: Vec<f64>,
    /// Standard deviation vector (one per entropy feature)
    pub std_dev: Vec<f64>,
}

/// Reference distributions for natural vs. AI content per modality.
///
/// Pre-computed from calibration datasets. Versioned and updatable.
#[derive(Clone, Debug)]
pub struct ReferenceDistributions {
    /// Parameters for natural (human/camera) content, indexed by Modality
    pub natural_params: Vec<(Modality, GaussianParams)>,
    /// Parameters for AI-generated content, indexed by Modality
    pub ai_params: Vec<(Modality, GaussianParams)>,
    /// Version of the reference distributions
    pub version: u32,
}

impl ReferenceDistributions {
    /// Looks up natural content parameters for a given modality.
    pub fn natural_model(&self, modality: Modality) -> Option<&GaussianParams> {
        self.natural_params
            .iter()
            .find(|(m, _)| *m == modality)
            .map(|(_, p)| p)
    }

    /// Looks up AI content parameters for a given modality.
    pub fn ai_model(&self, modality: Modality) -> Option<&GaussianParams> {
        self.ai_params
            .iter()
            .find(|(m, _)| *m == modality)
            .map(|(_, p)| p)
    }
}
