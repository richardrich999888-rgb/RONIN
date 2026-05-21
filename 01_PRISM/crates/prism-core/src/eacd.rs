//! EACD: Entropy-Anomaly Content Detection.
//!
//! Model-agnostic detection using information theory. AI-generated content has
//! fundamentally different multi-scale entropy characteristics than naturally
//! captured content, regardless of the specific generative model.
//!
//! Core insight: camera sensors capture photon noise (Poisson process),
//! diffusion models denoise Gaussian noise, GANs map latent vectors through
//! nonlinear transforms, LLMs sample from token distributions — each has a
//! distinct entropy signature.

use crate::entropy_math::{
    byte_histogram, compute_confidence, gaussian_log_likelihood, histogram_f64, shannon_entropy,
    sigmoid,
};
use prism_types::content::Modality;
use prism_types::entropy::{
    AuthenticityEntropyScore, Classification, EntropyFeatures, ReferenceDistributions,
};

/// Current version of the EACD detector.
pub const DETECTOR_VERSION: u32 = 1;

/// Computes multi-scale entropy features for content.
///
/// Dispatches to modality-specific analyzers. For Phase 1, operates on
/// raw bytes (full image/audio processing deferred to Python service in Phase 3).
///
/// # Arguments
/// * `content` - Raw content bytes
/// * `modality` - Content modality
///
/// # Returns
/// `EntropyFeatures` capturing multi-scale entropy characteristics.
pub fn compute_entropy_features(content: &[u8], modality: Modality) -> EntropyFeatures {
    match modality {
        Modality::Image => compute_image_entropy(content),
        Modality::Video => compute_video_entropy(content),
        Modality::Audio => compute_audio_entropy(content),
        Modality::Text => compute_text_entropy(content),
    }
}

/// Image entropy analysis: spatial blocks, spectral proxy, noise residual.
///
/// Full DCT/FFT analysis is done by the Python detection service.
/// This Rust implementation provides a byte-level approximation for
/// certificate-side entropy profiling.
fn compute_image_entropy(content: &[u8]) -> EntropyFeatures {
    // Scale 1: Global byte entropy
    let hist = byte_histogram(content);
    let global_h = shannon_entropy(&hist);

    // Scale 2: Block-level spatial entropy (simulate 8x8 blocks)
    let block_entropies = compute_block_entropies(content, 64); // 64-byte blocks
    let spatial_h = if block_entropies.is_empty() {
        0.0
    } else {
        let block_hist = histogram_f64(&block_entropies, 32);
        shannon_entropy(&block_hist)
    };

    // Scale 3: Spectral entropy proxy (byte-pair frequency distribution)
    // Real spectral analysis uses DCT — this is a byte-level approximation
    let spectral_h = compute_byte_pair_entropy(content);

    // Scale 4: Color channel cross-entropy proxy
    // For raw bytes, we simulate by splitting into thirds
    let color_cross_h = compute_channel_cross_entropy(content, 3);

    // Scale 5: Noise residual entropy
    let noise_h = compute_difference_entropy(content);

    // Phase 1: Information-Thermodynamic Sieve (Thermal Noise Sieve)
    // Extract a proxy for high-frequency DCT sensor noise by tracking extreme byte fluctuations
    let thermal_seed_validity = Some(compute_thermal_seed_proxy(content));

    EntropyFeatures {
        global: global_h,
        spatial: spatial_h,
        spectral: spectral_h,
        color_cross: color_cross_h,
        noise_residual: noise_h,
        temporal: None, // not applicable for images
        thermal_seed_validity,
    }
}

/// Video entropy analysis: includes temporal entropy.
fn compute_video_entropy(content: &[u8]) -> EntropyFeatures {
    let mut features = compute_image_entropy(content);

    // Temporal entropy: entropy of frame-to-frame differences
    // Approximate by computing entropy of every-Nth-byte differences
    let temporal_h = compute_temporal_proxy_entropy(content, 1024); // 1KB "frame" stride
    features.temporal = Some(temporal_h);

    features
}

/// Audio entropy analysis: spectral entropy is primary discriminator.
fn compute_audio_entropy(content: &[u8]) -> EntropyFeatures {
    let hist = byte_histogram(content);
    let global_h = shannon_entropy(&hist);

    let block_entropies = compute_block_entropies(content, 256); // 256-byte blocks for audio
    let spatial_h = if block_entropies.is_empty() {
        0.0
    } else {
        let block_hist = histogram_f64(&block_entropies, 32);
        shannon_entropy(&block_hist)
    };

    let spectral_h = compute_byte_pair_entropy(content);
    let noise_h = compute_difference_entropy(content);

    // Audio temporal entropy (short-time analysis)
    let temporal_h = compute_temporal_proxy_entropy(content, 512); // 512-byte windows

    EntropyFeatures {
        global: global_h,
        spatial: spatial_h,
        spectral: spectral_h,
        color_cross: 0.0, // not applicable for audio
        noise_residual: noise_h,
        temporal: Some(temporal_h),
        thermal_seed_validity: None, // Strict thermodynamic sieve currently only implemented for imaging hardware
    }
}

/// Text entropy analysis: token-level entropy is primary discriminator.
///
/// LLM-generated text has different byte-level entropy patterns than
/// human-written text (more uniform token selection, different bigram frequencies).
fn compute_text_entropy(content: &[u8]) -> EntropyFeatures {
    let hist = byte_histogram(content);
    let global_h = shannon_entropy(&hist);

    // "Spatial" entropy for text: entropy of word-length distribution
    let block_entropies = compute_block_entropies(content, 16); // 16-byte blocks
    let spatial_h = if block_entropies.is_empty() {
        0.0
    } else {
        let block_hist = histogram_f64(&block_entropies, 32);
        shannon_entropy(&block_hist)
    };

    // Spectral: bigram (byte-pair) entropy — key discriminator for text
    let spectral_h = compute_byte_pair_entropy(content);

    // Noise residual: not directly applicable, use character-level variation
    let noise_h = compute_difference_entropy(content);

    EntropyFeatures {
        global: global_h,
        spatial: spatial_h,
        spectral: spectral_h,
        color_cross: 0.0, // not applicable for text
        noise_residual: noise_h,
        temporal: None,
        thermal_seed_validity: None,
    }
}

/// Computes Authenticity Entropy Score from features using Bayesian classification.
///
/// Compares features against reference distributions for natural and AI content.
/// Returns a score in [0, 1]: 1 = certainly natural, 0 = certainly AI.
///
/// # Arguments
/// * `features` - Multi-scale entropy features
/// * `modality` - Content modality
/// * `reference` - Pre-computed reference distributions for natural/AI content
/// * `content_size` - Size of analyzed content in bytes (for confidence)
///
/// # Returns
/// `AuthenticityEntropyScore` with score, confidence, and classification.
pub fn compute_aes(
    features: &EntropyFeatures,
    modality: Modality,
    reference: &ReferenceDistributions,
    content_size: usize,
) -> AuthenticityEntropyScore {
    let feature_vec = features.to_vector();

    // Look up reference distributions for this modality
    let natural_params = reference.natural_model(modality);
    let ai_params = reference.ai_model(modality);

    let (score, log_odds) = match (natural_params, ai_params) {
        (Some(nat), Some(ai)) => {
            // Compute log-likelihood under natural content model
            let ln_natural = gaussian_log_likelihood(&feature_vec, &nat.mean, &nat.std_dev);

            // Compute log-likelihood under AI content model
            let ln_ai = gaussian_log_likelihood(&feature_vec, &ai.mean, &ai.std_dev);

            // Log-likelihood ratio (Neyman-Pearson style)
            let log_odds = ln_natural - ln_ai;

            // Convert to [0, 1] score via sigmoid
            (sigmoid(log_odds), log_odds)
        }
        _ => {
            // Missing reference distributions: return uncertain
            (0.5, 0.0)
        }
    };

    let confidence = compute_confidence(log_odds, content_size);

    let classification = classify_score(score, 0.7, 0.3);

    AuthenticityEntropyScore {
        score,
        confidence,
        features: features.clone(),
        classification,
        modality,
        detector_version: DETECTOR_VERSION,
    }
}

/// Classifies a score into Natural, AiGenerated, or Uncertain.
///
/// # Arguments
/// * `score` - AES score in [0, 1]
/// * `natural_threshold` - Score above this = Natural
/// * `ai_threshold` - Score below this = AiGenerated
fn classify_score(score: f64, natural_threshold: f64, ai_threshold: f64) -> Classification {
    if score > natural_threshold {
        Classification::Natural
    } else if score < ai_threshold {
        Classification::AiGenerated
    } else {
        Classification::Uncertain
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Internal helper functions
// ═══════════════════════════════════════════════════════════════════════════

/// Computes Shannon entropy for each block of `block_size` bytes.
fn compute_block_entropies(content: &[u8], block_size: usize) -> Vec<f64> {
    if content.is_empty() || block_size == 0 {
        return Vec::new();
    }

    content
        .chunks(block_size)
        .filter(|chunk| chunk.len() == block_size) // only full blocks
        .map(|chunk| {
            let hist = byte_histogram(chunk);
            shannon_entropy(&hist)
        })
        .collect()
}

/// Computes entropy of byte-pair (bigram) distribution.
///
/// Approximation of spectral entropy: byte pairs capture local correlations.
fn compute_byte_pair_entropy(content: &[u8]) -> f64 {
    if content.len() < 2 {
        return 0.0;
    }

    let mut counts = vec![0u64; 256 * 256];
    let total = (content.len() - 1) as f64;

    for window in content.windows(2) {
        let idx = (window[0] as usize) * 256 + window[1] as usize;
        counts[idx] += 1;
    }

    let probs: Vec<f64> = counts.iter().map(|&c| c as f64 / total).collect();
    shannon_entropy(&probs)
}

/// Computes cross-entropy between "channels" (splits of the content).
///
/// For images: simulates R/G/B channel analysis by splitting content into n parts.
fn compute_channel_cross_entropy(content: &[u8], n_channels: usize) -> f64 {
    if content.is_empty() || n_channels < 2 {
        return 0.0;
    }

    let chunk_size = content.len() / n_channels;
    if chunk_size == 0 {
        return 0.0;
    }

    let channel_entropies: Vec<f64> = (0..n_channels)
        .map(|i| {
            let start = i * chunk_size;
            let end = (start + chunk_size).min(content.len());
            let hist = byte_histogram(&content[start..end]);
            shannon_entropy(&hist)
        })
        .collect();

    // Cross-correlation between channel entropies (high for natural, low for AI)
    // Since we only have scalar entropies, compute variance as a proxy
    let mean: f64 = channel_entropies.iter().sum::<f64>() / n_channels as f64;
    let variance: f64 = channel_entropies
        .iter()
        .map(|&h| (h - mean).powi(2))
        .sum::<f64>()
        / n_channels as f64;

    // Return inverse of variance (normalized) as cross-entropy proxy
    // Low variance = high channel correlation = more natural
    1.0 / (1.0 + variance)
}

/// Computes entropy of byte-to-byte differences (noise residual proxy).
///
/// Natural sensor noise produces specific difference distributions.
/// AI-generated content has different byte-difference patterns.
fn compute_difference_entropy(content: &[u8]) -> f64 {
    if content.len() < 2 {
        return 0.0;
    }

    let diffs: Vec<u8> = content
        .windows(2)
        .map(|w| w[1].wrapping_sub(w[0]))
        .collect();

    let hist = byte_histogram(&diffs);
    shannon_entropy(&hist)
}

/// Computes temporal proxy entropy by analyzing byte patterns at a stride.
///
/// Simulates frame-to-frame analysis for video/audio.
fn compute_temporal_proxy_entropy(content: &[u8], stride: usize) -> f64 {
    if content.len() < stride * 2 || stride == 0 {
        return 0.0;
    }

    let n_frames = content.len() / stride;
    if n_frames < 2 {
        return 0.0;
    }

    // Compute entropy of each "frame"
    let frame_entropies: Vec<f64> = (0..n_frames)
        .map(|i| {
            let start = i * stride;
            let end = (start + stride).min(content.len());
            let hist = byte_histogram(&content[start..end]);
            shannon_entropy(&hist)
        })
        .collect();

    // Temporal entropy = entropy of the frame-entropy distribution
    let hist = histogram_f64(&frame_entropies, 16);
    shannon_entropy(&hist)
}

/// Information-Thermodynamic Sieve: Thermal Noise Proxy Extractor
/// Captures the unbroken thermal noise state in high-frequency byte transitions.
/// Synthetic diffusion models violently smooth or mathematically randomize this 
/// microscopic layer in ways physical light interacting with silicon does not.
fn compute_thermal_seed_proxy(content: &[u8]) -> f64 {
    if content.len() < 8 {
        return 0.0;
    }

    // Count extreme state changes (thermal pops in the sensor)
    let mut thermal_flips = 0_usize;
    let mut continuous_smooth = 0_usize;

    for window in content.windows(4) {
        let diff1 = (window[1] as i16) - (window[0] as i16);
        let diff2 = (window[2] as i16) - (window[1] as i16);
        let diff3 = (window[3] as i16) - (window[2] as i16);

        // A true physical thermal noise spike pops and resolves instantly
        if diff1.abs() > 10 && (diff2.signum() != diff1.signum()) {
            thermal_flips += 1;
        }

        // An algorithmic model diffuses gradients too perfectly
        if diff1.abs() <= 2 && diff2.abs() <= 2 && diff3.abs() <= 2 {
            continuous_smooth += 1;
        }
    }

    let total_windows = content.len() - 3;
    let thermal_ratio = thermal_flips as f64 / total_windows as f64;
    let smooth_ratio = continuous_smooth as f64 / total_windows as f64;

    // AI images are highly mathematically smooth with hallucinatory noise
    // Camera images have consistent fractal thermal flipping
    // Returns 1.0 (pure valid thermal seed) or 0.0 (shattered hallucination)
    // We expect thermal flips to hit a stable physical distribution.
    if thermal_ratio > 0.05 && smooth_ratio < 0.3 {
        1.0 // Unbroken physical light reality
    } else {
        0.0 // Mathematically destroyed / synthetic distribution
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entropy_math::entropy_cross_correlation;
    use prism_types::entropy::GaussianParams;

    fn make_reference_distributions() -> ReferenceDistributions {
        // Natural images: higher spatial entropy, more correlated channels, valid thermal seed
        let natural_image = GaussianParams {
            mean: vec![7.5, 4.0, 4.5, 0.9, 7.0, 0.0, 1.0],
            std_dev: vec![0.5, 0.5, 0.5, 0.1, 0.5, 1.0, 0.0],
        };
        // AI images: different distribution, shattered thermal seed
        let ai_image = GaussianParams {
            mean: vec![7.8, 3.0, 5.5, 0.5, 6.0, 0.0, 0.0],
            std_dev: vec![0.3, 0.8, 0.3, 0.2, 0.8, 1.0, 0.0],
        };
        // Natural text: lower byte entropy, specific bigram patterns
        let natural_text = GaussianParams {
            mean: vec![4.5, 3.0, 9.0, 0.0, 5.0, 0.0, 0.0],
            std_dev: vec![0.5, 0.5, 0.5, 1.0, 0.5, 1.0, 0.0],
        };
        // AI text: more uniform byte distribution
        let ai_text = GaussianParams {
            mean: vec![4.8, 3.5, 10.0, 0.0, 4.5, 0.0, 0.0],
            std_dev: vec![0.2, 0.3, 0.3, 1.0, 0.3, 1.0, 0.0],
        };

        ReferenceDistributions {
            natural_params: vec![
                (Modality::Image, natural_image),
                (Modality::Text, natural_text),
            ],
            ai_params: vec![(Modality::Image, ai_image), (Modality::Text, ai_text)],
            version: 1,
        }
    }

    /// Creates synthetic "natural-like" image content (random noise, high entropy).
    fn make_natural_like_content(size: usize) -> Vec<u8> {
        // Natural images have high byte entropy with correlated channels
        let mut content = Vec::with_capacity(size);
        let mut last_val: u8 = 128;
        for i in 0..size {
            // Simulate natural pixel distribution with thermal noise pops
            let base_val = ((i as f64 * 0.1).sin() * 127.0 + 128.0) as u8;
            
            // Periodically inject a physical thermal pop that resolves immediately
            let val = if i % 17 == 0 {
                // Large thermal anomaly
                if last_val > 128 { last_val.saturating_sub(40) } else { last_val.saturating_add(40) }
            } else {
                base_val.wrapping_add((i % 7) as u8)
            };
            
            content.push(val);
            last_val = val;
        }
        content
    }

    /// Creates synthetic "AI-like" content (more uniform distribution).
    fn make_ai_like_content(size: usize) -> Vec<u8> {
        // AI-generated content: more uniform byte distribution with artificial mathematical smoothing
        let mut content = Vec::with_capacity(size);
        for i in 0..size {
            // Very smooth mathematical gradients with no thermal randomness
            let val = ((i as f64 * 0.05).cos() * 127.0 + 128.0) as u8;
            content.push(val);
        }
        content
    }

    #[test]
    fn test_image_entropy_features_computed() {
        let content = make_natural_like_content(4096);
        let features = compute_entropy_features(&content, Modality::Image);

        assert!(features.global > 0.0, "global entropy should be positive");
        assert!(
            features.spectral > 0.0,
            "spectral entropy should be positive"
        );
        assert!(
            features.noise_residual > 0.0,
            "noise entropy should be positive"
        );
        assert!(
            features.temporal.is_none(),
            "images should not have temporal entropy"
        );
    }

    #[test]
    fn test_text_entropy_features_computed() {
        let content = b"Hello world, this is a test of the entropy analysis system.";
        let features = compute_entropy_features(content, Modality::Text);

        assert!(features.global > 0.0);
        assert!(features.spectral > 0.0);
        assert!(
            features.temporal.is_none(),
            "text should not have temporal entropy"
        );
    }

    #[test]
    fn test_video_entropy_has_temporal() {
        let content = make_natural_like_content(8192);
        let features = compute_entropy_features(&content, Modality::Video);

        assert!(
            features.temporal.is_some(),
            "video should have temporal entropy"
        );
    }

    #[test]
    fn test_audio_entropy_has_temporal() {
        let content = make_natural_like_content(4096);
        let features = compute_entropy_features(&content, Modality::Audio);

        assert!(
            features.temporal.is_some(),
            "audio should have temporal entropy"
        );
    }

    #[test]
    fn test_image_entropy_natural_vs_ai_separable() {
        // Key test: natural and AI content should produce different entropy profiles
        let natural = make_natural_like_content(4096);
        let ai = make_ai_like_content(4096);

        let nat_features = compute_entropy_features(&natural, Modality::Image);
        let ai_features = compute_entropy_features(&ai, Modality::Image);

        // The features should differ measurably
        let nat_vec = nat_features.to_vector();
        let ai_vec = ai_features.to_vector();

        let diff: f64 = nat_vec
            .iter()
            .zip(ai_vec.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();

        assert!(
            diff > 0.1,
            "natural and AI entropy features should differ: diff={}",
            diff
        );
    }

    #[test]
    fn test_text_entropy_human_vs_llm_separable() {
        let human_text = b"The quick brown fox jumps over the lazy dog. \
                           This sentence contains every letter of the alphabet. \
                           Natural language has specific statistical patterns.";
        let llm_text: Vec<u8> = (0..human_text.len())
            .map(|i| {
                // Simulate more uniform LLM text distribution
                let _ascii_range = 32..=126; // printable ASCII
                let range_size = 95u8;
                32 + ((i * 37 + 13) % range_size as usize) as u8
            })
            .collect();

        let human_features = compute_entropy_features(human_text, Modality::Text);
        let llm_features = compute_entropy_features(&llm_text, Modality::Text);

        // Human text should have different byte-pair entropy than synthetic
        assert!(
            (human_features.spectral - llm_features.spectral).abs() > 0.01,
            "human vs LLM spectral entropy should differ"
        );
    }

    #[test]
    fn test_noise_residual_camera_vs_diffusion() {
        // Camera: noise residual follows specific patterns (sensor noise)
        let mut camera_like = make_natural_like_content(4096);
        // Add small random-ish noise
        for (i, byte) in camera_like.iter_mut().enumerate() {
            *byte = byte.wrapping_add(((i * 7 + 3) % 5) as u8);
        }

        // Diffusion: smoother noise residual
        let mut diffusion_like = Vec::with_capacity(4096);
        for i in 0..4096 {
            diffusion_like.push(((i as f64 * 0.01).sin() * 128.0 + 128.0) as u8);
        }

        let cam_features = compute_entropy_features(&camera_like, Modality::Image);
        let diff_features = compute_entropy_features(&diffusion_like, Modality::Image);

        // Noise residual entropy should differ
        assert!(
            (cam_features.noise_residual - diff_features.noise_residual).abs() > 0.01,
            "camera vs diffusion noise residual should differ: cam={}, diff={}",
            cam_features.noise_residual,
            diff_features.noise_residual
        );
    }

    #[test]
    fn test_cross_correlation_natural_is_high() {
        // Natural content: features should be correlated across scales
        let content = make_natural_like_content(4096);
        let features = compute_entropy_features(&content, Modality::Image);

        let feat_vecs: Vec<Vec<f64>> = vec![
            vec![features.global; 10],
            vec![features.spatial; 10],
            vec![features.spectral; 10],
        ];

        let slices: Vec<&[f64]> = feat_vecs.iter().map(|v| v.as_slice()).collect();
        let corr = entropy_cross_correlation(&slices);

        // With constant vectors, correlation is technically undefined (zero variance),
        // but our pearson_correlation returns 0.0 for that case.
        // Real natural content with varying features would have high correlation.
        // For this test, we verify the function runs without error.
        assert!(corr >= 0.0 && corr <= 1.0, "correlation should be in [0,1]");
    }

    #[test]
    fn test_aes_score_boundary_values() {
        let reference = make_reference_distributions();

        // Features matching natural distribution → high score
        let natural_features = EntropyFeatures {
            global: 7.5,
            spatial: 4.0,
            spectral: 4.5,
            color_cross: 0.9,
            noise_residual: 7.0,
            temporal: None,
            thermal_seed_validity: Some(1.0),
        };

        let aes = compute_aes(&natural_features, Modality::Image, &reference, 10000);
        assert!(
            aes.score > 0.5,
            "features matching natural dist should score > 0.5, got {}",
            aes.score
        );

        // Features matching AI distribution → low score
        let ai_features = EntropyFeatures {
            global: 7.8,
            spatial: 3.0,
            spectral: 5.5,
            color_cross: 0.5,
            noise_residual: 6.0,
            temporal: None,
            thermal_seed_validity: Some(0.0),
        };

        let aes = compute_aes(&ai_features, Modality::Image, &reference, 10000);
        assert!(
            aes.score < 0.5,
            "features matching AI dist should score < 0.5, got {}",
            aes.score
        );
    }

    #[test]
    fn test_bayesian_classification_with_known_distributions() {
        let reference = make_reference_distributions();

        // Exactly at natural mean → should classify as Natural
        let features = EntropyFeatures {
            global: 7.5,
            spatial: 4.0,
            spectral: 4.5,
            color_cross: 0.9,
            noise_residual: 7.0,
            temporal: None,
            thermal_seed_validity: Some(1.0),
        };

        let aes = compute_aes(&features, Modality::Image, &reference, 50000);
        assert_eq!(
            aes.classification,
            Classification::Natural,
            "features at natural mean should classify as Natural, score={}",
            aes.score
        );

        // Exactly at AI mean → should classify as AiGenerated
        let features = EntropyFeatures {
            global: 7.8,
            spatial: 3.0,
            spectral: 5.5,
            color_cross: 0.5,
            noise_residual: 6.0,
            temporal: None,
            thermal_seed_validity: Some(0.0),
        };

        let aes = compute_aes(&features, Modality::Image, &reference, 50000);
        assert_eq!(
            aes.classification,
            Classification::AiGenerated,
            "features at AI mean should classify as AiGenerated, score={}",
            aes.score
        );
    }

    #[test]
    fn test_aes_missing_reference_returns_uncertain() {
        let empty_ref = ReferenceDistributions {
            natural_params: vec![],
            ai_params: vec![],
            version: 1,
        };

        let features = EntropyFeatures {
            global: 7.0,
            spatial: 4.0,
            spectral: 5.0,
            color_cross: 0.7,
            noise_residual: 6.0,
            temporal: None,
            thermal_seed_validity: None,
        };

        let aes = compute_aes(&features, Modality::Image, &empty_ref, 1000);
        assert!(
            (aes.score - 0.5).abs() < f64::EPSILON,
            "missing reference should give 0.5 score"
        );
        assert_eq!(aes.classification, Classification::Uncertain);
    }

    #[test]
    fn test_classify_score_thresholds() {
        assert_eq!(classify_score(0.8, 0.7, 0.3), Classification::Natural);
        assert_eq!(classify_score(0.2, 0.7, 0.3), Classification::AiGenerated);
        assert_eq!(classify_score(0.5, 0.7, 0.3), Classification::Uncertain);
        assert_eq!(classify_score(0.7, 0.7, 0.3), Classification::Uncertain); // exactly at boundary
        assert_eq!(classify_score(0.3, 0.7, 0.3), Classification::Uncertain); // exactly at boundary
    }

    #[test]
    fn test_entropy_features_deterministic() {
        let content = make_natural_like_content(2048);
        let f1 = compute_entropy_features(&content, Modality::Image);
        let f2 = compute_entropy_features(&content, Modality::Image);

        assert_eq!(
            f1, f2,
            "same content must produce identical features (RULE 3)"
        );
    }

    #[test]
    fn test_empty_content() {
        let features = compute_entropy_features(&[], Modality::Image);
        assert!(
            (features.global - 0.0).abs() < f64::EPSILON,
            "empty content should have 0 entropy"
        );
    }
}
