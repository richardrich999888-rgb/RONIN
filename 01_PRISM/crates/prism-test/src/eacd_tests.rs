//! EACD integration tests: entropy computation + classification.

use prism_core::eacd;
use prism_types::content::Modality;
use prism_types::entropy::{GaussianParams, ReferenceDistributions};

#[test]
fn test_compute_entropy_features_image() {
    let content: Vec<u8> = (0..4096).map(|i| (i % 256) as u8).collect();
    let features = eacd::compute_entropy_features(&content, Modality::Image);

    assert!(features.global > 0.0, "global entropy should be positive");
    assert!(features.spatial >= 0.0);
    assert!(features.spectral >= 0.0);
    assert!(features.noise_residual >= 0.0);
    assert!(features.temporal.is_none(), "images have no temporal entropy");
}

#[test]
fn test_compute_entropy_features_text() {
    let content = b"The quick brown fox jumps over the lazy dog. This is natural text.";
    let features = eacd::compute_entropy_features(content, Modality::Text);

    assert!(features.global > 0.0);
    assert!(features.temporal.is_none());
}

#[test]
fn test_classify_with_reference_distributions() {
    // Build calibration data
    let natural_params = GaussianParams {
        mean: vec![7.5, 3.5, 4.0, 5.0, 4.5, 0.0, 1.0],
        std_dev: vec![0.5, 0.5, 0.5, 0.5, 0.5, 1.0, 0.0],
    };
    let ai_params = GaussianParams {
        mean: vec![7.9, 2.0, 3.0, 3.5, 2.5, 0.0, 0.0],
        std_dev: vec![0.3, 0.5, 0.5, 0.5, 0.5, 1.0, 0.0],
    };

    let refs = ReferenceDistributions {
        natural_params: vec![(Modality::Image, natural_params)],
        ai_params: vec![(Modality::Image, ai_params)],
        version: 1,
    };

    // Generate "natural-like" content (high variety)
    let natural_content: Vec<u8> = (0..4096).map(|i| ((i * 7 + 13) % 256) as u8).collect();
    let features = eacd::compute_entropy_features(&natural_content, Modality::Image);
    let aes = eacd::compute_aes(&features, Modality::Image, &refs, natural_content.len());

    assert!(aes.score >= 0.0 && aes.score <= 1.0);
    assert!(aes.confidence >= 0.0 && aes.confidence <= 1.0);
}

#[test]
fn test_aes_score_boundaries() {
    let refs = ReferenceDistributions {
        natural_params: vec![(
            Modality::Text,
            GaussianParams {
                mean: vec![5.0, 3.0, 3.0, 3.0, 3.0, 0.0, 0.0],
                std_dev: vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            },
        )],
        ai_params: vec![(
            Modality::Text,
            GaussianParams {
                mean: vec![5.0, 3.0, 3.0, 3.0, 3.0, 0.0, 0.0],
                std_dev: vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0],
            },
        )],
        version: 1,
    };

    // With identical distributions, score should be near 0.5
    let content = b"test content for score boundary analysis";
    let features = eacd::compute_entropy_features(content, Modality::Text);
    let aes = eacd::compute_aes(&features, Modality::Text, &refs, content.len());

    assert!(
        (aes.score - 0.5).abs() < 0.1,
        "Equal distributions should give score near 0.5, got {}",
        aes.score
    );
}

#[test]
fn test_entropy_features_deterministic() {
    let content: Vec<u8> = (0..2048).map(|i| (i % 256) as u8).collect();

    let features1 = eacd::compute_entropy_features(&content, Modality::Image);
    let features2 = eacd::compute_entropy_features(&content, Modality::Image);

    assert_eq!(features1.global, features2.global, "Entropy must be deterministic");
    assert_eq!(features1.spatial, features2.spatial);
    assert_eq!(features1.spectral, features2.spectral);
}
