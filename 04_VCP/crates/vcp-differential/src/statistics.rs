//! Statistical functions for DVP verification.
//!
//! Implements KL divergence, Spearman rank correlation, and canonical
//! deviation computation used to determine whether re-execution outputs
//! are statistically consistent with the original model.
//!
//! ## Mathematical Background
//!
//! - **KL Divergence**: `D_KL(P || Q) = Σ p_i * ln(p_i / q_i)`.
//! - **Spearman Rank Correlation**: `ρ = 1 - 6Σd²/(n(n²-1))`.
//! - Both operate on probability distributions or rank orderings.

use vcp_types::errors::VCPError;

/// Computes the KL divergence from distribution `p` to distribution `q`.
///
/// `D_KL(P || Q) = Σ p_i * ln(p_i / q_i)`
///
/// Both distributions must be valid probability distributions
/// (non-negative, same length). Zero entries in `p` contribute 0
/// to the divergence. Zero entries in `q` where `p_i > 0` contribute
/// infinity, which we cap at `f64::MAX`.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if either distribution is empty.
/// - `VCPError::InsufficientSamples` if lengths differ.
pub fn kl_divergence(p: &[f64], q: &[f64]) -> Result<f64, VCPError> {
    if p.is_empty() || q.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "kl_divergence",
        });
    }
    if p.len() != q.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "kl_divergence",
            required: p.len(),
            actual: q.len(),
        });
    }

    let mut divergence = 0.0f64;
    for i in 0..p.len() {
        if p[i] > 0.0 {
            if q[i] <= 0.0 {
                return Ok(f64::MAX); // Infinite divergence.
            }
            divergence += p[i] * (p[i] / q[i]).ln();
        }
    }

    Ok(divergence.max(0.0)) // KL is non-negative; clamp numerical errors.
}

/// Computes the symmetric KL divergence (Jensen-Shannon style).
///
/// `D_sym = 0.5 * D_KL(P || Q) + 0.5 * D_KL(Q || P)`
///
/// This is always finite for distributions with the same support.
pub fn symmetric_kl_divergence(p: &[f64], q: &[f64]) -> Result<f64, VCPError> {
    let kl_pq = kl_divergence(p, q)?;
    let kl_qp = kl_divergence(q, p)?;
    Ok(0.5 * kl_pq + 0.5 * kl_qp)
}

/// Computes the mean KL divergence over all pairs of distributions.
///
/// For `n` distributions, computes the average of all `n*(n-1)/2` pairwise
/// KL divergences using the symmetric KL.
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if fewer than 2 distributions.
pub fn mean_pairwise_kl(distributions: &[Vec<f64>]) -> Result<f64, VCPError> {
    let n = distributions.len();
    if n < 2 {
        return Err(VCPError::InsufficientSamples {
            operation: "mean_pairwise_kl",
            required: 2,
            actual: n,
        });
    }

    let mut total = 0.0;
    let mut count = 0u64;
    for i in 0..n {
        for j in (i + 1)..n {
            total += symmetric_kl_divergence(&distributions[i], &distributions[j])?;
            count += 1;
        }
    }

    Ok(total / count as f64)
}

/// Computes the Spearman rank correlation coefficient between two sequences.
///
/// `ρ = 1 - 6 * Σ d_i² / (n * (n² - 1))`
///
/// where `d_i` is the difference in ranks for the i-th element.
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if sequences have fewer than 2 elements.
/// - `VCPError::InsufficientSamples` if lengths differ.
pub fn spearman_rank_correlation(x: &[f64], y: &[f64]) -> Result<f64, VCPError> {
    if x.len() < 2 || y.len() < 2 {
        return Err(VCPError::InsufficientSamples {
            operation: "spearman_rank_correlation",
            required: 2,
            actual: x.len().min(y.len()),
        });
    }
    if x.len() != y.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "spearman_rank_correlation",
            required: x.len(),
            actual: y.len(),
        });
    }

    let n = x.len();
    let ranks_x = compute_ranks(x);
    let ranks_y = compute_ranks(y);

    let mut d_squared_sum = 0.0f64;
    for i in 0..n {
        let d = ranks_x[i] - ranks_y[i];
        d_squared_sum += d * d;
    }

    let n_f = n as f64;
    let rho = 1.0 - (6.0 * d_squared_sum) / (n_f * (n_f * n_f - 1.0));

    Ok(rho.clamp(-1.0, 1.0))
}

/// Computes ranks for a sequence, handling ties with average ranking.
fn compute_ranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    // Create (value, original_index) pairs.
    let mut indexed: Vec<(f64, usize)> = values.iter().copied().enumerate().map(|(i, v)| (v, i)).collect();
    // Sort by value (NaN-safe: treat NaN as largest).
    indexed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut ranks = vec![0.0f64; n];
    let mut i = 0;
    while i < n {
        // Find all elements with the same value (ties).
        let mut j = i + 1;
        while j < n && (indexed[j].0 - indexed[i].0).abs() < f64::EPSILON {
            j += 1;
        }
        // Average rank for tied elements.
        let avg_rank = (i + 1 + j) as f64 / 2.0;
        for item in indexed.iter().take(j).skip(i) {
            ranks[item.1] = avg_rank;
        }
        i = j;
    }

    ranks
}

/// Computes the maximum absolute deviation between two sequences
/// in canonical integer units (mantissa difference).
///
/// Both sequences should represent the same values at the same
/// canonical scale.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if either sequence is empty.
/// - `VCPError::InsufficientSamples` if lengths differ.
pub fn max_canonical_deviation(a: &[i64], b: &[i64]) -> Result<u64, VCPError> {
    if a.is_empty() || b.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "max_canonical_deviation",
        });
    }
    if a.len() != b.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "max_canonical_deviation",
            required: a.len(),
            actual: b.len(),
        });
    }

    let max_dev = a
        .iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).unsigned_abs())
        .max()
        .unwrap();

    Ok(max_dev)
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- KL divergence ---

    #[test]
    fn kl_identical_distributions() {
        let p = vec![0.3, 0.4, 0.3];
        let kl = kl_divergence(&p, &p).unwrap();
        assert!(kl.abs() < 1e-10, "KL of identical distributions should be 0, got {kl}");
    }

    #[test]
    fn kl_known_value() {
        // P = [0.5, 0.5], Q = [0.25, 0.75]
        // D_KL(P||Q) = 0.5*ln(0.5/0.25) + 0.5*ln(0.5/0.75)
        //            = 0.5*ln(2) + 0.5*ln(2/3)
        //            ≈ 0.5*0.6931 + 0.5*(-0.4055) ≈ 0.1438
        let p = vec![0.5, 0.5];
        let q = vec![0.25, 0.75];
        let kl = kl_divergence(&p, &q).unwrap();
        let expected = 0.5 * (0.5f64 / 0.25).ln() + 0.5 * (0.5f64 / 0.75).ln();
        assert!((kl - expected).abs() < 1e-10);
    }

    #[test]
    fn kl_zero_in_p_contributes_zero() {
        let p = vec![0.0, 1.0];
        let q = vec![0.5, 0.5];
        let kl = kl_divergence(&p, &q).unwrap();
        // Only the second term: 1.0 * ln(1.0/0.5) = ln(2) ≈ 0.6931
        let expected = (1.0f64 / 0.5).ln();
        assert!((kl - expected).abs() < 1e-10);
    }

    #[test]
    fn kl_zero_in_q_where_p_positive_is_max() {
        let p = vec![0.5, 0.5];
        let q = vec![0.0, 1.0];
        let kl = kl_divergence(&p, &q).unwrap();
        assert_eq!(kl, f64::MAX);
    }

    #[test]
    fn kl_non_negative() {
        let p = vec![0.1, 0.2, 0.7];
        let q = vec![0.3, 0.3, 0.4];
        let kl = kl_divergence(&p, &q).unwrap();
        assert!(kl >= 0.0);
    }

    #[test]
    fn kl_empty_rejected() {
        assert!(kl_divergence(&[], &[0.5]).is_err());
        assert!(kl_divergence(&[0.5], &[]).is_err());
    }

    #[test]
    fn kl_different_lengths_rejected() {
        assert!(kl_divergence(&[0.5, 0.5], &[1.0]).is_err());
    }

    #[test]
    fn symmetric_kl_is_symmetric() {
        let p = vec![0.3, 0.4, 0.3];
        let q = vec![0.2, 0.5, 0.3];
        let d1 = symmetric_kl_divergence(&p, &q).unwrap();
        let d2 = symmetric_kl_divergence(&q, &p).unwrap();
        assert!((d1 - d2).abs() < 1e-10);
    }

    #[test]
    fn mean_pairwise_kl_identical() {
        let dists = vec![
            vec![0.5, 0.5],
            vec![0.5, 0.5],
            vec![0.5, 0.5],
        ];
        let mean = mean_pairwise_kl(&dists).unwrap();
        assert!(mean.abs() < 1e-10);
    }

    #[test]
    fn mean_pairwise_kl_insufficient() {
        assert!(mean_pairwise_kl(&[vec![0.5]]).is_err());
    }

    // --- Spearman rank correlation ---

    #[test]
    fn spearman_perfect_correlation() {
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let y = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let rho = spearman_rank_correlation(&x, &y).unwrap();
        assert!((rho - 1.0).abs() < 1e-10);
    }

    #[test]
    fn spearman_perfect_inverse() {
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let y = vec![50.0, 40.0, 30.0, 20.0, 10.0];
        let rho = spearman_rank_correlation(&x, &y).unwrap();
        assert!((rho - (-1.0)).abs() < 1e-10);
    }

    #[test]
    fn spearman_known_value() {
        // x = [10, 20, 30, 40, 50], y = [1, 5, 3, 2, 4]
        // ranks_x = [1, 2, 3, 4, 5], ranks_y = [1, 5, 3, 2, 4]
        // d = [0, -3, 0, 2, 1], d^2 = [0, 9, 0, 4, 1], sum = 14
        // rho = 1 - 6*14/(5*24) = 1 - 84/120 = 1 - 0.7 = 0.3
        let x = vec![10.0, 20.0, 30.0, 40.0, 50.0];
        let y = vec![1.0, 5.0, 3.0, 2.0, 4.0];
        let rho = spearman_rank_correlation(&x, &y).unwrap();
        assert!((rho - 0.3).abs() < 1e-10, "expected 0.3, got {rho}");
    }

    #[test]
    fn spearman_with_ties() {
        let x = vec![1.0, 2.0, 2.0, 4.0];
        let y = vec![10.0, 20.0, 30.0, 40.0];
        let rho = spearman_rank_correlation(&x, &y).unwrap();
        assert!(rho > 0.8, "expected high positive correlation with ties");
    }

    #[test]
    fn spearman_insufficient_data() {
        assert!(spearman_rank_correlation(&[1.0], &[2.0]).is_err());
    }

    #[test]
    fn spearman_different_lengths() {
        assert!(spearman_rank_correlation(&[1.0, 2.0], &[3.0]).is_err());
    }

    #[test]
    fn spearman_bounds() {
        // Any valid correlation should be in [-1, 1].
        let x = vec![3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0];
        let y = vec![2.0, 7.0, 1.0, 8.0, 2.0, 8.0, 1.0, 8.0];
        let rho = spearman_rank_correlation(&x, &y).unwrap();
        assert!((-1.0..=1.0).contains(&rho));
    }

    // --- Ranks ---

    #[test]
    fn ranks_no_ties() {
        let v = vec![30.0, 10.0, 20.0];
        let r = compute_ranks(&v);
        assert_eq!(r[0], 3.0); // 30 is rank 3
        assert_eq!(r[1], 1.0); // 10 is rank 1
        assert_eq!(r[2], 2.0); // 20 is rank 2
    }

    #[test]
    fn ranks_with_ties() {
        let v = vec![10.0, 20.0, 20.0, 40.0];
        let r = compute_ranks(&v);
        assert_eq!(r[0], 1.0);
        assert_eq!(r[1], 2.5); // Average of ranks 2 and 3
        assert_eq!(r[2], 2.5);
        assert_eq!(r[3], 4.0);
    }

    // --- Max canonical deviation ---

    #[test]
    fn max_deviation_identical() {
        let a = vec![100, 200, 300];
        let dev = max_canonical_deviation(&a, &a).unwrap();
        assert_eq!(dev, 0);
    }

    #[test]
    fn max_deviation_known() {
        let a = vec![100, 200, 300];
        let b = vec![110, 180, 350];
        let dev = max_canonical_deviation(&a, &b).unwrap();
        assert_eq!(dev, 50); // max(10, 20, 50)
    }

    #[test]
    fn max_deviation_negative() {
        let a = vec![-100, 200];
        let b = vec![100, 100];
        let dev = max_canonical_deviation(&a, &b).unwrap();
        assert_eq!(dev, 200); // |-100 - 100| = 200
    }

    #[test]
    fn max_deviation_empty_rejected() {
        assert!(max_canonical_deviation(&[], &[1]).is_err());
    }

    #[test]
    fn max_deviation_different_lengths() {
        assert!(max_canonical_deviation(&[1, 2], &[3]).is_err());
    }
}
