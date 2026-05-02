//! PRISM Entropy Adapter crate.
//!
//! Implements the [`EntropyComputer`] port trait from `prism-core::ports`
//! using pure Rust entropy math (already in `prism-core::entropy_math`).
//!
//! ## Features
//! - Byte-level Shannon entropy computation
//! - Multi-scale entropy profile generation
//! - Block-based spatial entropy
//! - Spectral entropy via DCT approximation
//! - Perceptual hashing (byte-level SHA3 fallback)

use prism_core::entropy_math;
use prism_core::ports::EntropyComputer;
use prism_types::certificate::CPCError;
use prism_types::content::Modality;
use prism_types::crypto::PerceptualHash;
use prism_types::entropy::EntropyProfile;
use sha3::{Digest, Sha3_256};

/// Real entropy computation adapter implementing `EntropyComputer`.
///
/// Uses the pure math functions from `prism-core::entropy_math` to compute
/// entropy profiles for content of any modality.
pub struct PrismEntropy;

impl PrismEntropy {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PrismEntropy {
    fn default() -> Self {
        Self::new()
    }
}

impl EntropyComputer for PrismEntropy {
    fn compute_profile(
        &self,
        content: &[u8],
        modality: Modality,
    ) -> Result<EntropyProfile, CPCError> {
        if content.is_empty() {
            return Err(CPCError::EmptyContent);
        }

        // Global byte-level entropy
        let hist = entropy_math::byte_histogram(content);
        let output_entropy = entropy_math::shannon_entropy(&hist);

        // Spectral entropy: approximate via block-level frequency analysis
        let spectral_entropy = compute_spectral_entropy(content);

        // Noise residual entropy: high-frequency component estimation
        let noise_residual_entropy = compute_noise_residual_entropy(content);

        // Modality-specific features
        let spatial_entropy = match modality {
            Modality::Image | Modality::Video => Some(compute_spatial_entropy(content)),
            _ => None,
        };

        let temporal_entropy = match modality {
            Modality::Video | Modality::Audio => Some(compute_temporal_entropy(content)),
            _ => None,
        };

        let color_cross_entropy = match modality {
            Modality::Image | Modality::Video => Some(compute_color_cross_entropy(content)),
            _ => None,
        };

        let token_entropy = match modality {
            Modality::Text => Some(compute_token_entropy(content)),
            _ => None,
        };

        // Process entropy bounds: based on modality and content characteristics
        let process_entropy_bounds = compute_process_bounds(output_entropy, modality);

        Ok(EntropyProfile {
            output_entropy,
            spectral_entropy,
            spatial_entropy,
            temporal_entropy,
            noise_residual_entropy,
            color_cross_entropy,
            token_entropy,
            process_entropy_bounds,
        })
    }

    fn perceptual_hash(
        &self,
        content: &[u8],
        _modality: Modality,
    ) -> Result<PerceptualHash, CPCError> {
        if content.is_empty() {
            return Err(CPCError::EmptyContent);
        }

        // Phase 2: SHA3-256 based perceptual hash fallback.
        // Real perceptual hashing (pHash, dHash) requires image decoding
        // which is deferred to Phase 3 with proper image codec support.
        //
        // This hash is content-dependent and deterministic, satisfying
        // the CPC signing requirement. It won't survive transforms like
        // resize/compression (true perceptual hashes do), but serves as
        // a cryptographic content fingerprint for Phase 2.
        let hash = Sha3_256::digest(content);
        Ok(PerceptualHash(hash.to_vec()))
    }
}

/// Compute noise residual entropy via high-pass filtering.
fn compute_noise_residual_entropy(content: &[u8]) -> f64 {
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

/// Compute spectral entropy by analyzing block-level frequency variation.
///
/// Approximates DCT/FFT spectral analysis using block variance distribution.
fn compute_spectral_entropy(content: &[u8]) -> f64 {
    let block_size = 64;
    if content.len() < block_size {
        let hist = entropy_math::byte_histogram(content);
        return entropy_math::shannon_entropy(&hist);
    }

    // Compute variance of each block
    let mut block_variances = Vec::new();
    for chunk in content.chunks(block_size) {
        if chunk.len() < block_size / 2 {
            break;
        }
        let mean = chunk.iter().map(|&b| b as f64).sum::<f64>() / chunk.len() as f64;
        let var = chunk
            .iter()
            .map(|&b| {
                let d = b as f64 - mean;
                d * d
            })
            .sum::<f64>()
            / chunk.len() as f64;
        block_variances.push(var);
    }

    if block_variances.is_empty() {
        return 0.0;
    }

    // Entropy of the variance distribution
    let hist = entropy_math::histogram_f64(&block_variances, 32);
    entropy_math::shannon_entropy(&hist)
}

/// Compute spatial entropy by analyzing byte distribution in grid blocks.
fn compute_spatial_entropy(content: &[u8]) -> f64 {
    let block_size = 256;
    if content.len() < block_size {
        let hist = entropy_math::byte_histogram(content);
        return entropy_math::shannon_entropy(&hist);
    }

    // Compute per-block entropy and then entropy of those entropies
    let mut block_entropies = Vec::new();
    for chunk in content.chunks(block_size) {
        if chunk.len() < block_size / 2 {
            break;
        }
        let hist = entropy_math::byte_histogram(chunk);
        block_entropies.push(entropy_math::shannon_entropy(&hist));
    }

    if block_entropies.is_empty() {
        return 0.0;
    }

    let hist = entropy_math::histogram_f64(&block_entropies, 16);
    entropy_math::shannon_entropy(&hist)
}

/// Compute temporal entropy by analyzing sequential block variation.
fn compute_temporal_entropy(content: &[u8]) -> f64 {
    let block_size = 512;
    if content.len() < block_size * 2 {
        return 0.0;
    }

    // Compute differences between consecutive blocks
    let mut diffs = Vec::new();
    let chunks: Vec<&[u8]> = content.chunks(block_size).collect();
    for i in 1..chunks.len() {
        if chunks[i].len() < block_size / 2 || chunks[i - 1].len() < block_size / 2 {
            break;
        }
        let min_len = chunks[i].len().min(chunks[i - 1].len());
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

/// Compute color cross-entropy by splitting content into pseudo-channels.
fn compute_color_cross_entropy(content: &[u8]) -> f64 {
    if content.len() < 6 {
        return 0.0;
    }

    // Treat consecutive byte triples as R, G, B channels
    let mut r_hist = [0u64; 256];
    let mut g_hist = [0u64; 256];
    let mut b_hist = [0u64; 256];
    let mut count = 0u64;

    for chunk in content.chunks_exact(3) {
        r_hist[chunk[0] as usize] += 1;
        g_hist[chunk[1] as usize] += 1;
        b_hist[chunk[2] as usize] += 1;
        count += 1;
    }

    if count == 0 {
        return 0.0;
    }

    let to_probs = |hist: &[u64; 256]| -> Vec<f64> {
        hist.iter().map(|&c| c as f64 / count as f64).collect()
    };

    let r_probs = to_probs(&r_hist);
    let g_probs = to_probs(&g_hist);

    // Cross-entropy between R and G channels
    entropy_math::cross_entropy(&r_probs, &g_probs)
}

/// Compute token-level entropy for text content.
fn compute_token_entropy(content: &[u8]) -> f64 {
    // Use bigrams (2-byte windows) as pseudo-tokens
    if content.len() < 2 {
        let hist = entropy_math::byte_histogram(content);
        return entropy_math::shannon_entropy(&hist);
    }

    let mut bigram_counts = std::collections::HashMap::new();
    let total = (content.len() - 1) as f64;

    for window in content.windows(2) {
        let key = (window[0], window[1]);
        *bigram_counts.entry(key).or_insert(0u64) += 1;
    }

    let probs: Vec<f64> = bigram_counts.values().map(|&c| c as f64 / total).collect();
    entropy_math::shannon_entropy(&probs)
}

/// Compute process entropy bounds based on output entropy and modality.
fn compute_process_bounds(output_entropy: f64, modality: Modality) -> (f64, f64) {
    // Natural content typically has higher entropy variance.
    // AI content is bounded by the generation process.
    let (min_factor, max_factor) = match modality {
        Modality::Image => (0.6, 1.2),
        Modality::Video => (0.5, 1.3),
        Modality::Audio => (0.4, 1.1),
        Modality::Text => (0.3, 1.0),
    };
    (output_entropy * min_factor, output_entropy * max_factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_profile_image() {
        let entropy = PrismEntropy::new();
        let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
        let profile = entropy
            .compute_profile(&content, Modality::Image)
            .unwrap();

        assert!(profile.output_entropy > 0.0);
        assert!(profile.spectral_entropy >= 0.0);
        assert!(profile.spatial_entropy.is_some());
        assert!(profile.temporal_entropy.is_none());
        assert!(profile.color_cross_entropy.is_some());
        assert!(profile.token_entropy.is_none());
        assert!(profile.noise_residual_entropy >= 0.0);
    }

    #[test]
    fn test_compute_profile_text() {
        let entropy = PrismEntropy::new();
        let content = b"The quick brown fox jumps over the lazy dog. This is sample text.";
        let profile = entropy
            .compute_profile(content, Modality::Text)
            .unwrap();

        assert!(profile.output_entropy > 0.0);
        assert!(profile.spatial_entropy.is_none());
        assert!(profile.temporal_entropy.is_none());
        assert!(profile.color_cross_entropy.is_none());
        assert!(profile.token_entropy.is_some());
    }

    #[test]
    fn test_compute_profile_video() {
        let entropy = PrismEntropy::new();
        let content: Vec<u8> = (0..4096).map(|i| ((i * 7) % 256) as u8).collect();
        let profile = entropy
            .compute_profile(&content, Modality::Video)
            .unwrap();

        assert!(profile.spatial_entropy.is_some());
        assert!(profile.temporal_entropy.is_some());
        assert!(profile.color_cross_entropy.is_some());
    }

    #[test]
    fn test_compute_profile_audio() {
        let entropy = PrismEntropy::new();
        let content: Vec<u8> = (0..2048).map(|i| ((i * 13) % 256) as u8).collect();
        let profile = entropy
            .compute_profile(&content, Modality::Audio)
            .unwrap();

        assert!(profile.temporal_entropy.is_some());
        assert!(profile.spatial_entropy.is_none());
    }

    #[test]
    fn test_compute_profile_empty_fails() {
        let entropy = PrismEntropy::new();
        let result = entropy.compute_profile(&[], Modality::Image);
        assert!(result.is_err());
    }

    #[test]
    fn test_uniform_data_high_entropy() {
        let entropy = PrismEntropy::new();
        let content: Vec<u8> = (0..=255).cycle().take(4096).collect();
        let profile = entropy
            .compute_profile(&content, Modality::Image)
            .unwrap();

        // Uniform data should have near-maximum byte entropy (~8.0 bits)
        assert!(
            profile.output_entropy > 7.9,
            "uniform data should have high entropy, got {}",
            profile.output_entropy
        );
    }

    #[test]
    fn test_constant_data_low_entropy() {
        let entropy = PrismEntropy::new();
        let content = vec![42u8; 4096];
        let profile = entropy
            .compute_profile(&content, Modality::Image)
            .unwrap();

        // Constant data should have zero entropy
        assert!(
            profile.output_entropy < 0.01,
            "constant data should have near-zero entropy, got {}",
            profile.output_entropy
        );
    }

    #[test]
    fn test_perceptual_hash_deterministic() {
        let entropy = PrismEntropy::new();
        let content = b"test content for hashing";
        let h1 = entropy.perceptual_hash(content, Modality::Image).unwrap();
        let h2 = entropy.perceptual_hash(content, Modality::Image).unwrap();
        assert_eq!(h1.0, h2.0);
    }

    #[test]
    fn test_perceptual_hash_different_content() {
        let entropy = PrismEntropy::new();
        let h1 = entropy
            .perceptual_hash(b"content_a", Modality::Image)
            .unwrap();
        let h2 = entropy
            .perceptual_hash(b"content_b", Modality::Image)
            .unwrap();
        assert_ne!(h1.0, h2.0);
    }

    #[test]
    fn test_perceptual_hash_empty_fails() {
        let entropy = PrismEntropy::new();
        let result = entropy.perceptual_hash(&[], Modality::Image);
        assert!(result.is_err());
    }

    #[test]
    fn test_process_bounds_ordered() {
        let entropy = PrismEntropy::new();
        let content: Vec<u8> = (0..1024).map(|i| (i % 256) as u8).collect();
        let profile = entropy
            .compute_profile(&content, Modality::Image)
            .unwrap();

        let (h_min, h_max) = profile.process_entropy_bounds;
        assert!(h_min <= h_max, "h_min ({}) should be <= h_max ({})", h_min, h_max);
        assert!(h_min >= 0.0);
    }
}
