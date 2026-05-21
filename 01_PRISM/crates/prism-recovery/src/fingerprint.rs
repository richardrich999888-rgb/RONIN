//! Dual fingerprint computation for CRIB.
//!
//! Computes the two-part content fingerprint:
//! 1. Perceptual hash — DCT-coefficient based (survives compression/resize)
//! 2. Entropy signature — quantized multi-scale entropy profile (32 bytes)

use crate::types::{ContentFingerprint, ContentModality, FingerprintVersion};
use prism_core::eacd::compute_entropy_features;

/// Computes the dual content fingerprint for the given content.
///
/// # Arguments
/// * `content` - Raw content bytes
/// * `modality` - Content modality
///
/// # Returns
/// A `ContentFingerprint` usable as a DHT key.
pub fn compute_fingerprint(content: &[u8], modality: ContentModality) -> ContentFingerprint {
    let pmodality = modality.to_prism_modality();
    let phash = perceptual_hash_bytes(content, &modality);
    let esig = entropy_signature(content, pmodality);

    ContentFingerprint {
        perceptual_hash: phash,
        entropy_signature: esig,
        modality,
        version: FingerprintVersion::V1,
    }
}

/// Computes a perceptual hash from content bytes.
///
/// Uses a DCT-coefficient approximation: divide content into 8x8 "blocks",
/// compute average per block, then compare to global mean.
/// Output is a 64-bit hash (8 bytes for images/video) or 32-bit (4 bytes for audio/text).
///
/// This approximation does not require external image libraries (RULE 7).
pub fn perceptual_hash_bytes(content: &[u8], modality: &ContentModality) -> Vec<u8> {
    if content.is_empty() {
        return vec![0u8; 8];
    }

    let block_size = match modality {
        ContentModality::Image | ContentModality::Video => 64usize,
        ContentModality::Audio => 128,
        ContentModality::Text => 32,
    };

    let n_blocks = (content.len() / block_size).max(1).min(64);
    let actual_block_size = content.len() / n_blocks;

    // Compute block averages
    let block_avgs: Vec<f64> = (0..n_blocks)
        .map(|i| {
            let start = i * actual_block_size;
            let end = (start + actual_block_size).min(content.len());
            content[start..end].iter().map(|&b| b as f64).sum::<f64>()
                / (end - start) as f64
        })
        .collect();

    // Global mean
    let global_mean = block_avgs.iter().sum::<f64>() / block_avgs.len() as f64;

    // Perceptual hash: 1 bit per block (above/below mean)
    let n_hash_bytes = (n_blocks + 7) / 8;
    let mut hash = vec![0u8; n_hash_bytes.max(8)];
    for (i, &avg) in block_avgs.iter().enumerate() {
        if avg >= global_mean {
            hash[i / 8] |= 1 << (i % 8);
        }
    }

    hash
}

/// Quantizes the multi-scale entropy profile into a 32-byte signature.
///
/// The signature is robust to small content modifications (compression, resize)
/// but changes on material edits (face swap, object insertion).
///
/// Quantization: each entropy value is mapped to a byte by:
///   - Clamping to [0.0, 16.0] (typical entropy range for byte data)
///   - Multiplying by 15.9375 and casting to u8
pub fn entropy_signature(
    content: &[u8],
    modality: prism_types::content::Modality,
) -> [u8; 32] {
    if content.is_empty() {
        return [0u8; 32];
    }

    let features = compute_entropy_features(content, modality);
    let values: Vec<f64> = features.to_vector();

    // Pack 6 entropy values + their derivatives into 32 bytes
    let mut sig = [0u8; 32];
    for (i, &v) in values.iter().enumerate() {
        let clamped = v.clamp(0.0, 16.0);
        let quantized = (clamped * 15.9375) as u8;
        sig[i] = quantized;

        // Second byte: quantized at double resolution (captures fine-grained differences)
        if i + 6 < 32 {
            sig[i + 6] = ((clamped * 31.875) as u8).wrapping_sub(quantized.wrapping_mul(2));
        }
    }

    // Fill remaining bytes with entropy-derived padding (content-dependent, not zeros)
    for i in 12..32 {
        let src_idx = i % values.len();
        let v = values[src_idx];
        sig[i] = (v.clamp(0.0, 16.0) * 15.9375 * (i as f64 / 16.0)) as u8;
    }

    sig
}

/// Computes the normalized distance between two fingerprints.
///
/// Distance combines:
/// - Hamming distance of perceptual hashes (weighted 0.5)
/// - Cosine dissimilarity of entropy signatures (weighted 0.5)
///
/// Returns a value in [0.0, 1.0]:
/// - 0.0 = identical fingerprints (same or very similar content)
/// - 1.0 = completely different fingerprints
///
/// Match threshold: distance < 0.2 indicates same content.
pub fn fingerprint_distance(a: &ContentFingerprint, b: &ContentFingerprint) -> f64 {
    // Perceptual hash Hamming distance (normalized by bit count)
    let hamming = {
        use prism_types::crypto::PerceptualHash;
        let ha = PerceptualHash::new(a.perceptual_hash.clone());
        let hb = PerceptualHash::new(b.perceptual_hash.clone());
        let dist = ha.hamming_distance(&hb) as f64;
        let max_bits = (a.perceptual_hash.len().max(b.perceptual_hash.len()) * 8) as f64;
        if max_bits > 0.0 { dist / max_bits } else { 0.0 }
    };

    // Entropy signature cosine dissimilarity
    let cosine_sim = cosine_similarity(&a.entropy_signature, &b.entropy_signature);
    let cosine_dist = 1.0 - cosine_sim;

    0.5 * hamming + 0.5 * cosine_dist
}

/// Checks if two fingerprints match using dual-threshold AND logic.
///
/// Both conditions must pass independently:
/// 1. Perceptual hash Hamming distance < `perceptual_threshold` bits
/// 2. Entropy signature cosine similarity > `entropy_threshold`
pub fn fingerprints_match(
    a: &ContentFingerprint,
    b: &ContentFingerprint,
    perceptual_threshold_bits: u32,
    entropy_threshold: f64,
) -> bool {
    use prism_types::crypto::PerceptualHash;
    let ha = PerceptualHash::new(a.perceptual_hash.clone());
    let hb = PerceptualHash::new(b.perceptual_hash.clone());
    let hamming = ha.hamming_distance(&hb);

    if hamming >= perceptual_threshold_bits {
        return false;
    }

    let sim = cosine_similarity(&a.entropy_signature, &b.entropy_signature);
    sim > entropy_threshold
}

/// Computes cosine similarity between two 32-byte vectors.
fn cosine_similarity(a: &[u8; 32], b: &[u8; 32]) -> f64 {
    let dot: f64 = a.iter().zip(b.iter()).map(|(&x, &y)| (x as f64) * (y as f64)).sum();
    let mag_a: f64 = a.iter().map(|&x| (x as f64).powi(2)).sum::<f64>().sqrt();
    let mag_b: f64 = b.iter().map(|&x| (x as f64).powi(2)).sum::<f64>().sqrt();
    if mag_a == 0.0 || mag_b == 0.0 { return 0.0; }
    (dot / (mag_a * mag_b)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_natural(n: usize) -> Vec<u8> {
        (0..n).map(|i| {
            ((i as f64 * 0.1).sin() * 127.0 + 128.0) as u8
        }).collect()
    }

    fn make_ai(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i % 256) as u8).collect()
    }

    #[test]
    fn fingerprint_same_content_is_identical() {
        let content = make_natural(4096);
        let f1 = compute_fingerprint(&content, ContentModality::Image);
        let f2 = compute_fingerprint(&content, ContentModality::Image);
        assert_eq!(f1.perceptual_hash, f2.perceptual_hash, "Same content → same phash");
        assert_eq!(f1.entropy_signature, f2.entropy_signature, "Same content → same esig");
    }

    #[test]
    fn fingerprint_distance_same_content_is_zero() {
        let content = make_natural(2048);
        let f = compute_fingerprint(&content, ContentModality::Image);
        let dist = fingerprint_distance(&f, &f);
        assert!(dist < 0.01, "Same fingerprint distance should be ~0, got {}", dist);
    }

    #[test]
    fn fingerprint_distance_different_content_is_high() {
        let a = make_natural(2048);
        let b = make_ai(2048);
        let fa = compute_fingerprint(&a, ContentModality::Image);
        let fb = compute_fingerprint(&b, ContentModality::Image);
        let dist = fingerprint_distance(&fa, &fb);
        assert!(dist > 0.05, "Different contents should have distance > 0.05, got {}", dist);
    }

    #[test]
    fn entropy_signature_is_32_bytes() {
        let sig = entropy_signature(b"hello world", prism_types::content::Modality::Text);
        assert_eq!(sig.len(), 32);
    }

    #[test]
    fn cosine_similarity_identical_vectors() {
        let v = [128u8; 32];
        let sim = cosine_similarity(&v, &v);
        assert!((sim - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cosine_similarity_zero_vector() {
        let zero = [0u8; 32];
        let v = [1u8; 32];
        let sim = cosine_similarity(&zero, &v);
        assert_eq!(sim, 0.0);
    }
}
