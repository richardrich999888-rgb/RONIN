//! Mahalanobis distance computation for CognoPrint verification.
//!
//! The Mahalanobis distance measures how far an observation vector is from
//! the center of a multivariate distribution, accounting for correlations
//! between dimensions. For a response vector x, mean μ, and inverse
//! covariance Σ⁻¹:
//!
//! ```text
//! d²(x, μ) = (x - μ)ᵀ · Σ⁻¹ · (x - μ)
//! d(x, μ) = √(d²)
//! ```
//!
//! This is the core metric used in CognoPrint challenge verification:
//! if d(x, μ) < threshold, the response is consistent with the registered
//! fingerprint.
//!
//! ## Numerical Notes
//!
//! All computations use f64 arithmetic. For canonical deterministic comparison,
//! the final distance is compared against a threshold with an explicit tolerance.

use vcp_types::errors::VCPError;

/// Computes the squared Mahalanobis distance between a vector and a mean.
///
/// ```text
/// d²(x, μ) = (x - μ)ᵀ · Σ⁻¹ · (x - μ)
/// ```
///
/// # Arguments
///
/// * `x` — The observation vector.
/// * `mean` — The distribution mean vector (μ).
/// * `inv_covariance` — Inverse covariance matrix (Σ⁻¹), row-major, dim × dim.
/// * `dim` — Vector/matrix dimension.
///
/// # Returns
///
/// The squared Mahalanobis distance (always ≥ 0).
///
/// # Errors
///
/// - `VCPError::CanonicalOverflow` if dimensions mismatch.
/// - `VCPError::CanonicalNaN` if computation produces NaN.
pub fn mahalanobis_distance_squared(
    x: &[f64],
    mean: &[f64],
    inv_covariance: &[f64],
    dim: usize,
) -> Result<f64, VCPError> {
    if x.len() != dim {
        return Err(VCPError::CanonicalOverflow {
            description: format!("x length {} != dim {dim}", x.len()),
        });
    }
    if mean.len() != dim {
        return Err(VCPError::CanonicalOverflow {
            description: format!("mean length {} != dim {dim}", mean.len()),
        });
    }
    if inv_covariance.len() != dim * dim {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "inv_covariance length {} != dim² {}",
                inv_covariance.len(),
                dim * dim
            ),
        });
    }

    // Compute δ = x - μ.
    let delta: Vec<f64> = x.iter().zip(mean.iter()).map(|(xi, mi)| xi - mi).collect();

    // Compute Σ⁻¹ · δ.
    let mut sigma_inv_delta = vec![0.0f64; dim];
    for i in 0..dim {
        for j in 0..dim {
            sigma_inv_delta[i] += inv_covariance[i * dim + j] * delta[j];
        }
    }

    // Compute δᵀ · (Σ⁻¹ · δ).
    let mut d_sq = 0.0f64;
    for i in 0..dim {
        d_sq += delta[i] * sigma_inv_delta[i];
    }

    if d_sq.is_nan() {
        return Err(VCPError::CanonicalNaN);
    }

    // Clamp to non-negative (numerical precision can make it slightly negative).
    if d_sq < 0.0 {
        d_sq = 0.0;
    }

    Ok(d_sq)
}

/// Computes the Mahalanobis distance (square root of squared distance).
///
/// # Arguments
///
/// Same as `mahalanobis_distance_squared`.
///
/// # Returns
///
/// The Mahalanobis distance d(x, μ) ≥ 0.
pub fn mahalanobis_distance(
    x: &[f64],
    mean: &[f64],
    inv_covariance: &[f64],
    dim: usize,
) -> Result<f64, VCPError> {
    let d_sq = mahalanobis_distance_squared(x, mean, inv_covariance, dim)?;
    Ok(d_sq.sqrt())
}

/// Computes the average Mahalanobis distance across multiple response vectors.
///
/// Used when a challenge contains multiple probes — the average distance
/// determines whether the model's behavior is consistent with its fingerprint.
///
/// # Arguments
///
/// * `responses` — Set of response vectors.
/// * `mean` — The registered mean vector.
/// * `inv_covariance` — The registered inverse covariance matrix.
/// * `dim` — Vector dimension.
///
/// # Errors
///
/// - Propagates errors from `mahalanobis_distance`.
/// - `VCPError::EmptyInput` if `responses` is empty.
pub fn average_mahalanobis_distance(
    responses: &[Vec<f64>],
    mean: &[f64],
    inv_covariance: &[f64],
    dim: usize,
) -> Result<f64, VCPError> {
    if responses.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "average_mahalanobis",
        });
    }

    let mut total = 0.0f64;
    for response in responses {
        total += mahalanobis_distance(response, mean, inv_covariance, dim)?;
    }

    Ok(total / responses.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_distance_at_mean() {
        let mean = vec![1.0, 2.0, 3.0];
        let x = vec![1.0, 2.0, 3.0];
        let inv_cov = vec![
            1.0, 0.0, 0.0,
            0.0, 1.0, 0.0,
            0.0, 0.0, 1.0,
        ];
        let d = mahalanobis_distance(&x, &mean, &inv_cov, 3).unwrap();
        assert!((d - 0.0).abs() < 1e-10);
    }

    #[test]
    fn identity_covariance_equals_euclidean() {
        let mean = vec![0.0, 0.0];
        let x = vec![3.0, 4.0];
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        let d = mahalanobis_distance(&x, &mean, &inv_cov, 2).unwrap();
        assert!((d - 5.0).abs() < 1e-10); // √(9 + 16) = 5
    }

    #[test]
    fn scaled_covariance() {
        // If Σ = diag(4, 1), then Σ⁻¹ = diag(0.25, 1).
        // x = (2, 0), μ = (0, 0).
        // d² = 2² * 0.25 + 0² * 1 = 1.0.
        let mean = vec![0.0, 0.0];
        let x = vec![2.0, 0.0];
        let inv_cov = vec![0.25, 0.0, 0.0, 1.0];
        let d_sq = mahalanobis_distance_squared(&x, &mean, &inv_cov, 2).unwrap();
        assert!((d_sq - 1.0).abs() < 1e-10);
    }

    #[test]
    fn correlated_covariance() {
        // Σ = [[2, 1], [1, 2]], Σ⁻¹ = [[2/3, -1/3], [-1/3, 2/3]].
        let mean = vec![0.0, 0.0];
        let x = vec![1.0, 1.0];
        let inv_cov = vec![2.0/3.0, -1.0/3.0, -1.0/3.0, 2.0/3.0];
        let d_sq = mahalanobis_distance_squared(&x, &mean, &inv_cov, 2).unwrap();
        // d² = [1,1] · [[2/3, -1/3], [-1/3, 2/3]] · [1,1]ᵀ
        //     = [1,1] · [1/3, 1/3]ᵀ = 2/3.
        assert!((d_sq - 2.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn dimension_mismatch_x() {
        let mean = vec![0.0, 0.0];
        let x = vec![1.0]; // Wrong dimension.
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        assert!(mahalanobis_distance(&x, &mean, &inv_cov, 2).is_err());
    }

    #[test]
    fn dimension_mismatch_mean() {
        let mean = vec![0.0]; // Wrong dimension.
        let x = vec![1.0, 2.0];
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        assert!(mahalanobis_distance(&x, &mean, &inv_cov, 2).is_err());
    }

    #[test]
    fn dimension_mismatch_covariance() {
        let mean = vec![0.0, 0.0];
        let x = vec![1.0, 2.0];
        let inv_cov = vec![1.0]; // Wrong size.
        assert!(mahalanobis_distance(&x, &mean, &inv_cov, 2).is_err());
    }

    #[test]
    fn distance_is_non_negative() {
        let mean = vec![5.0, -3.0];
        let x = vec![-1.0, 7.0];
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        let d = mahalanobis_distance(&x, &mean, &inv_cov, 2).unwrap();
        assert!(d >= 0.0);
    }

    #[test]
    fn average_distance_single() {
        let mean = vec![0.0, 0.0];
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        let responses = vec![vec![3.0, 4.0]];
        let avg = average_mahalanobis_distance(&responses, &mean, &inv_cov, 2).unwrap();
        assert!((avg - 5.0).abs() < 1e-10);
    }

    #[test]
    fn average_distance_multiple() {
        let mean = vec![0.0];
        let inv_cov = vec![1.0];
        let responses = vec![
            vec![3.0],
            vec![5.0],
        ];
        let avg = average_mahalanobis_distance(&responses, &mean, &inv_cov, 1).unwrap();
        assert!((avg - 4.0).abs() < 1e-10);
    }

    #[test]
    fn average_distance_empty() {
        let mean = vec![0.0];
        let inv_cov = vec![1.0];
        assert!(average_mahalanobis_distance(&[], &mean, &inv_cov, 1).is_err());
    }

    #[test]
    fn squared_distance_1d() {
        // 1D case: x=5, μ=2, σ²=4, σ⁻²=0.25.
        // d² = (5-2)² × 0.25 = 2.25.
        let d_sq = mahalanobis_distance_squared(
            &[5.0], &[2.0], &[0.25], 1,
        ).unwrap();
        assert!((d_sq - 2.25).abs() < 1e-10);
    }
}
