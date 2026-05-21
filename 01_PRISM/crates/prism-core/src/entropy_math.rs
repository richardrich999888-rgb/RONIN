//! Pure information-theoretic math for PRISM EACD mechanism.
//!
//! All functions are deterministic (RULE 3) and have no external dependencies.
//! Uses ordered operations and explicit summation to prevent floating-point
//! non-determinism across platforms.

/// Shannon entropy of a probability distribution.
///
/// H(P) = -SUM(p_i * log2(p_i)), with the convention 0 * log2(0) = 0.
///
/// # Arguments
/// * `probs` - A probability distribution (values should sum to ~1.0)
///
/// # Returns
/// Entropy in bits. Minimum 0.0 (single symbol), maximum log2(n) (uniform).
pub fn shannon_entropy(probs: &[f64]) -> f64 {
    let mut h = 0.0_f64;
    for &p in probs {
        if p > 0.0 {
            h -= p * p.log2();
        }
    }
    h
}

/// Cross-entropy between distributions P and Q.
///
/// H(P, Q) = -SUM(p_i * log2(q_i))
///
/// Measures the average number of bits needed to encode samples from P
/// using a code optimized for Q. Always >= H(P) (Shannon entropy).
///
/// # Panics
/// Panics if P and Q have different lengths.
pub fn cross_entropy(p: &[f64], q: &[f64]) -> f64 {
    assert_eq!(p.len(), q.len(), "distributions must have equal length");
    let mut h = 0.0_f64;
    for i in 0..p.len() {
        if p[i] > 0.0 && q[i] > 0.0 {
            h -= p[i] * q[i].log2();
        }
    }
    h
}

/// KL divergence D_KL(P || Q) = H(P, Q) - H(P).
///
/// Measures how different Q is from P. Always >= 0, = 0 iff P == Q.
pub fn kl_divergence(p: &[f64], q: &[f64]) -> f64 {
    cross_entropy(p, q) - shannon_entropy(p)
}

/// Computes a normalized histogram (probability distribution) from byte data.
///
/// Returns a 256-element array where element i is the probability of byte value i.
/// Deterministic: same input always produces same output.
pub fn byte_histogram(data: &[u8]) -> [f64; 256] {
    let mut counts = [0u64; 256];
    for &b in data {
        counts[b as usize] += 1;
    }
    let total = data.len() as f64;
    let mut probs = [0.0_f64; 256];
    if total > 0.0 {
        for i in 0..256 {
            probs[i] = counts[i] as f64 / total;
        }
    }
    probs
}

/// Computes a histogram from floating-point values with a specified number of bins.
///
/// Values are linearly mapped from [min, max] into `num_bins` bins.
/// Returns a probability distribution (sums to ~1.0).
///
/// # Arguments
/// * `values` - Input values
/// * `num_bins` - Number of histogram bins
///
/// # Returns
/// A Vec of probabilities, one per bin.
pub fn histogram_f64(values: &[f64], num_bins: usize) -> Vec<f64> {
    if values.is_empty() || num_bins == 0 {
        return vec![0.0; num_bins.max(1)];
    }

    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);

    let mut counts = vec![0u64; num_bins];

    if (max - min).abs() < f64::EPSILON {
        // All values are the same — put everything in the middle bin
        counts[num_bins / 2] = values.len() as u64;
    } else {
        let range = max - min;
        for &v in values {
            let bin = ((v - min) / range * (num_bins as f64 - 1.0)).round() as usize;
            let bin = bin.min(num_bins - 1);
            counts[bin] += 1;
        }
    }

    let total = values.len() as f64;
    counts.iter().map(|&c| c as f64 / total).collect()
}

/// Gaussian (normal) log-likelihood of a feature vector given parameters.
///
/// Computes SUM_i( -0.5 * ((x_i - mu_i) / sigma_i)^2 - ln(sigma_i) - 0.5*ln(2*pi) )
///
/// Assumes independent features (diagonal covariance).
///
/// # Arguments
/// * `features` - Observed feature vector
/// * `mean` - Mean vector of the Gaussian
/// * `std_dev` - Standard deviation vector
///
/// # Returns
/// Log-likelihood (negative; less negative = more likely)
pub fn gaussian_log_likelihood(features: &[f64], mean: &[f64], std_dev: &[f64]) -> f64 {
    assert_eq!(features.len(), mean.len());
    assert_eq!(features.len(), std_dev.len());

    let ln_2pi = (2.0 * core::f64::consts::PI).ln();
    let mut ll = 0.0_f64;

    for i in 0..features.len() {
        let sigma = if std_dev[i] > f64::EPSILON {
            std_dev[i]
        } else {
            f64::EPSILON
        };
        let z = (features[i] - mean[i]) / sigma;
        ll += -0.5 * z * z - sigma.ln() - 0.5 * ln_2pi;
    }

    ll
}

/// Sigmoid function: maps any real number to (0, 1).
///
/// sigmoid(x) = 1 / (1 + exp(-x))
///
/// Used to convert log-odds to probability scores.
pub fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        let exp_neg_x = (-x).exp();
        1.0 / (1.0 + exp_neg_x)
    } else {
        // Numerically stable form for negative x
        let exp_x = x.exp();
        exp_x / (1.0 + exp_x)
    }
}

/// Computes confidence in an AES score based on log-odds magnitude and content size.
///
/// Higher |log_odds| and larger content → higher confidence.
/// Returns a value in [0, 1].
///
/// # Arguments
/// * `log_odds` - Log-likelihood ratio (natural - AI)
/// * `content_size` - Size of analyzed content in bytes
pub fn compute_confidence(log_odds: f64, content_size: usize) -> f64 {
    // Confidence from log-odds magnitude: how far from the decision boundary
    let odds_confidence = (2.0 * sigmoid(log_odds.abs()) - 1.0).min(1.0);

    // Confidence from content size: more data → more reliable estimate
    // Saturates around 10KB for images, 1KB for text
    let size_factor = 1.0 - (-((content_size as f64) / 5000.0)).exp();

    // Combined confidence (geometric mean for balanced weighting)
    (odds_confidence * size_factor).sqrt()
}

/// Computes pairwise Pearson correlation coefficients between entropy feature vectors.
///
/// Natural content has higher cross-correlation between entropy scales.
/// AI content has lower (more decorrelated) entropy patterns.
///
/// # Arguments
/// * `features` - Slice of feature vectors (e.g., [spatial, spectral, temporal, noise])
///
/// # Returns
/// Mean absolute pairwise correlation in [0, 1]. 1 = perfectly correlated.
pub fn entropy_cross_correlation(features: &[&[f64]]) -> f64 {
    if features.len() < 2 {
        return 1.0; // single feature = trivially correlated with itself
    }

    let mut total_corr = 0.0_f64;
    let mut pair_count = 0u32;

    for i in 0..features.len() {
        for j in (i + 1)..features.len() {
            let corr = pearson_correlation(features[i], features[j]);
            total_corr += corr.abs();
            pair_count += 1;
        }
    }

    if pair_count == 0 {
        return 0.0;
    }
    total_corr / pair_count as f64
}

/// Pearson correlation coefficient between two vectors.
///
/// r = cov(X,Y) / (std(X) * std(Y))
/// Returns a value in [-1, 1]. Returns 0.0 if either vector has zero variance.
fn pearson_correlation(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n == 0 {
        return 0.0;
    }

    let n_f = n as f64;
    let mean_x: f64 = x[..n].iter().sum::<f64>() / n_f;
    let mean_y: f64 = y[..n].iter().sum::<f64>() / n_f;

    let mut cov = 0.0_f64;
    let mut var_x = 0.0_f64;
    let mut var_y = 0.0_f64;

    for i in 0..n {
        let dx = x[i] - mean_x;
        let dy = y[i] - mean_y;
        cov += dx * dy;
        var_x += dx * dx;
        var_y += dy * dy;
    }

    let denom = (var_x * var_y).sqrt();
    if denom < f64::EPSILON {
        return 0.0;
    }
    cov / denom
}

/// Computes the Hamming distance between two byte slices interpreted as bit strings.
///
/// Counts the number of differing bits.
pub fn hamming_distance(a: &[u8], b: &[u8]) -> u32 {
    let min_len = a.len().min(b.len());
    let max_len = a.len().max(b.len());
    let mut distance: u32 = 0;

    for i in 0..min_len {
        distance += (a[i] ^ b[i]).count_ones();
    }
    // Extra bytes count as all different
    distance += ((max_len - min_len) * 8) as u32;
    distance
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-10;

    #[test]
    fn test_shannon_entropy_uniform_distribution() {
        // Uniform distribution over 256 symbols: H = log2(256) = 8.0 bits
        let probs = [1.0 / 256.0; 256];
        let h = shannon_entropy(&probs);
        assert!(
            (h - 8.0).abs() < EPSILON,
            "H(uniform_256) should be 8.0, got {}",
            h
        );
    }

    #[test]
    fn test_shannon_entropy_uniform_small() {
        // Uniform over 4 symbols: H = log2(4) = 2.0 bits
        let probs = [0.25, 0.25, 0.25, 0.25];
        let h = shannon_entropy(&probs);
        assert!(
            (h - 2.0).abs() < EPSILON,
            "H(uniform_4) should be 2.0, got {}",
            h
        );
    }

    #[test]
    fn test_shannon_entropy_single_symbol_is_zero() {
        // Single certain outcome: H = 0
        let probs = [1.0, 0.0, 0.0];
        let h = shannon_entropy(&probs);
        assert!(
            h.abs() < EPSILON,
            "H(deterministic) should be 0.0, got {}",
            h
        );
    }

    #[test]
    fn test_shannon_entropy_empty_is_zero() {
        let h = shannon_entropy(&[]);
        assert!(h.abs() < EPSILON);
    }

    #[test]
    fn test_shannon_entropy_binary_one_bit() {
        // Fair coin: H = 1.0 bit
        let probs = [0.5, 0.5];
        let h = shannon_entropy(&probs);
        assert!(
            (h - 1.0).abs() < EPSILON,
            "H(fair_coin) should be 1.0, got {}",
            h
        );
    }

    #[test]
    fn test_shannon_entropy_skewed_binary() {
        // Skewed: H < 1.0
        let probs = [0.9, 0.1];
        let h = shannon_entropy(&probs);
        assert!(
            h > 0.0 && h < 1.0,
            "H(0.9,0.1) should be in (0,1), got {}",
            h
        );
        // Known value: H(0.9, 0.1) ≈ 0.469
        assert!((h - 0.4689955935).abs() < 1e-6);
    }

    #[test]
    fn test_cross_entropy_equal_distributions() {
        // H(P, P) = H(P) when P == Q
        let p = [0.25, 0.25, 0.25, 0.25];
        let ce = cross_entropy(&p, &p);
        let h = shannon_entropy(&p);
        assert!((ce - h).abs() < EPSILON, "H(P,P) should equal H(P)");
    }

    #[test]
    fn test_cross_entropy_geq_entropy() {
        // H(P, Q) >= H(P) always (Gibbs' inequality)
        let p = [0.7, 0.2, 0.1];
        let q = [0.3, 0.4, 0.3];
        let ce = cross_entropy(&p, &q);
        let h = shannon_entropy(&p);
        assert!(
            ce >= h - EPSILON,
            "cross_entropy should be >= shannon_entropy"
        );
    }

    #[test]
    fn test_kl_divergence_zero_for_identical() {
        let p = [0.5, 0.3, 0.2];
        let kl = kl_divergence(&p, &p);
        assert!(kl.abs() < EPSILON, "KL(P||P) should be 0, got {}", kl);
    }

    #[test]
    fn test_kl_divergence_positive() {
        let p = [0.7, 0.2, 0.1];
        let q = [0.3, 0.4, 0.3];
        let kl = kl_divergence(&p, &q);
        assert!(
            kl > 0.0,
            "KL(P||Q) should be positive for P != Q, got {}",
            kl
        );
    }

    #[test]
    fn test_byte_histogram_uniform() {
        // All 256 byte values appearing once
        let data: Vec<u8> = (0u8..=255).collect();
        let hist = byte_histogram(&data);
        let expected = 1.0 / 256.0;
        for &p in &hist {
            assert!((p - expected).abs() < EPSILON);
        }
    }

    #[test]
    fn test_byte_histogram_single_value() {
        let data = vec![42u8; 100];
        let hist = byte_histogram(&data);
        assert!((hist[42] - 1.0).abs() < EPSILON);
        for i in 0..256 {
            if i != 42 {
                assert!(hist[i].abs() < EPSILON);
            }
        }
    }

    #[test]
    fn test_byte_histogram_empty() {
        let hist = byte_histogram(&[]);
        for &p in &hist {
            assert!(p.abs() < EPSILON);
        }
    }

    #[test]
    fn test_histogram_f64_uniform() {
        let values: Vec<f64> = (0..100).map(|i| i as f64).collect();
        let hist = histogram_f64(&values, 10);
        assert_eq!(hist.len(), 10);
        // Each bin should get ~10% of values
        for &p in &hist {
            assert!(p > 0.0, "all bins should be non-empty for uniform data");
        }
        let sum: f64 = hist.iter().sum();
        assert!((sum - 1.0).abs() < EPSILON, "histogram should sum to 1.0");
    }

    #[test]
    fn test_histogram_f64_single_value() {
        let values = vec![5.0; 50];
        let hist = histogram_f64(&values, 10);
        assert_eq!(hist.len(), 10);
        // All values go to center bin
        assert!((hist[5] - 1.0).abs() < EPSILON);
    }

    #[test]
    fn test_gaussian_log_likelihood_at_mean() {
        // Feature exactly at mean should give maximum likelihood
        let features = vec![0.0, 0.0];
        let mean = vec![0.0, 0.0];
        let std_dev = vec![1.0, 1.0];

        let ll_at_mean = gaussian_log_likelihood(&features, &mean, &std_dev);

        // Shift away from mean
        let features_off = vec![3.0, 3.0];
        let ll_off = gaussian_log_likelihood(&features_off, &mean, &std_dev);

        assert!(
            ll_at_mean > ll_off,
            "likelihood at mean ({}) should be > likelihood off mean ({})",
            ll_at_mean,
            ll_off
        );
    }

    #[test]
    fn test_gaussian_log_likelihood_known_value() {
        // For N(0,1), log-likelihood of x=0 is -0.5*ln(2*pi) ≈ -0.9189
        let features = vec![0.0];
        let mean = vec![0.0];
        let std_dev = vec![1.0];
        let ll = gaussian_log_likelihood(&features, &mean, &std_dev);
        let expected = -0.5 * (2.0 * core::f64::consts::PI).ln();
        assert!(
            (ll - expected).abs() < 1e-10,
            "ll={}, expected={}",
            ll,
            expected
        );
    }

    #[test]
    fn test_sigmoid_boundary_values() {
        // sigmoid(0) = 0.5
        assert!((sigmoid(0.0) - 0.5).abs() < EPSILON);

        // sigmoid(large positive) ≈ 1.0
        assert!((sigmoid(100.0) - 1.0).abs() < 1e-6);

        // sigmoid(large negative) ≈ 0.0
        assert!(sigmoid(-100.0).abs() < 1e-6);

        // sigmoid is monotonically increasing
        assert!(sigmoid(1.0) > sigmoid(0.0));
        assert!(sigmoid(0.0) > sigmoid(-1.0));
    }

    #[test]
    fn test_sigmoid_symmetry() {
        // sigmoid(-x) = 1 - sigmoid(x)
        for &x in &[0.5, 1.0, 2.0, 5.0, 10.0] {
            let sum = sigmoid(x) + sigmoid(-x);
            assert!(
                (sum - 1.0).abs() < 1e-12,
                "sigmoid(x)+sigmoid(-x) should be 1.0"
            );
        }
    }

    #[test]
    fn test_compute_confidence_increases_with_content_size() {
        let log_odds = 2.0; // fairly confident classification

        let conf_small = compute_confidence(log_odds, 100);
        let conf_medium = compute_confidence(log_odds, 1000);
        let conf_large = compute_confidence(log_odds, 10000);

        assert!(
            conf_large > conf_medium,
            "confidence should increase with content size: {} > {}",
            conf_large,
            conf_medium
        );
        assert!(
            conf_medium > conf_small,
            "confidence should increase with content size: {} > {}",
            conf_medium,
            conf_small
        );
    }

    #[test]
    fn test_compute_confidence_increases_with_log_odds() {
        let size = 5000;

        let conf_low = compute_confidence(0.5, size);
        let conf_high = compute_confidence(5.0, size);

        assert!(
            conf_high > conf_low,
            "confidence should increase with |log_odds|: {} > {}",
            conf_high,
            conf_low
        );
    }

    #[test]
    fn test_compute_confidence_bounded_zero_one() {
        for &lo in &[-100.0, -1.0, 0.0, 1.0, 100.0] {
            for &size in &[0, 100, 10000] {
                let c = compute_confidence(lo, size);
                assert!(
                    c >= 0.0 && c <= 1.0,
                    "confidence should be in [0,1], got {}",
                    c
                );
            }
        }
    }

    #[test]
    fn test_entropy_cross_correlation_perfectly_correlated() {
        // Same data repeated = correlation 1.0
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let b = vec![2.0, 4.0, 6.0, 8.0, 10.0]; // a * 2
        let corr = entropy_cross_correlation(&[&a, &b]);
        assert!(
            (corr - 1.0).abs() < 1e-10,
            "perfectly correlated features should have correlation 1.0, got {}",
            corr
        );
    }

    #[test]
    fn test_entropy_cross_correlation_uncorrelated() {
        // Orthogonal-ish vectors
        let a = vec![1.0, 0.0, -1.0, 0.0];
        let b = vec![0.0, 1.0, 0.0, -1.0];
        let corr = entropy_cross_correlation(&[&a, &b]);
        assert!(
            corr < 0.1,
            "orthogonal features should have near-zero correlation, got {}",
            corr
        );
    }

    #[test]
    fn test_entropy_cross_correlation_single_feature() {
        let a = vec![1.0, 2.0, 3.0];
        let corr = entropy_cross_correlation(&[&a]);
        assert!(
            (corr - 1.0).abs() < EPSILON,
            "single feature = trivially 1.0"
        );
    }

    #[test]
    fn test_hamming_distance_identical() {
        let a = [0xAB, 0xCD, 0xEF];
        assert_eq!(hamming_distance(&a, &a), 0);
    }

    #[test]
    fn test_hamming_distance_one_bit() {
        let a = [0b0000_0000u8];
        let b = [0b0000_0001u8];
        assert_eq!(hamming_distance(&a, &b), 1);
    }

    #[test]
    fn test_hamming_distance_all_bits() {
        let a = [0x00u8];
        let b = [0xFFu8];
        assert_eq!(hamming_distance(&a, &b), 8);
    }

    #[test]
    fn test_hamming_distance_different_lengths() {
        let a = [0x00u8; 2]; // 16 bits
        let b = [0x00u8; 3]; // 24 bits
                             // Extra byte = 8 extra different bits
        assert_eq!(hamming_distance(&a, &b), 8);
    }
}
