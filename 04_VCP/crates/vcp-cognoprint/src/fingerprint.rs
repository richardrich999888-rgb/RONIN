//! CognoPrint fingerprint registration.
//!
//! A `CognoPrint` fingerprint captures the statistical behavior of an AI model
//! by recording its responses to a set of structured probe inputs. The fingerprint
//! stores the mean response vector and inverse covariance matrix needed for
//! Mahalanobis distance verification.
//!
//! ## Registration Protocol (Section 7.1)
//!
//! 1. Generate `num_probes` structured probe inputs.
//! 2. Feed each probe to the model, record activation-level responses.
//! 3. Compute mean vector μ and covariance matrix Σ from responses.
//! 4. Compute Σ⁻¹ (inverse covariance) for efficient verification.
//! 5. Commit to the fingerprint via domain-separated SHA-256 ("fingerprint").

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::AgentId;

/// A registered CognoPrint fingerprint for an AI model.
///
/// Contains the statistical profile (mean, inverse covariance) computed
/// during registration, plus the binding commitment.
///
/// ## Invariants
///
/// - `dimension > 0`: The response vector must have at least one element.
/// - `mean.len() == dimension`: Mean vector matches declared dimension.
/// - `inv_covariance.len() == dimension * dimension`: Square matrix in row-major order.
/// - `probe_count >= dimension`: At least as many probes as dimensions for a valid covariance.
#[derive(Debug, Clone, PartialEq)]
pub struct CognoPrint {
    /// The agent this fingerprint belongs to.
    agent_id: AgentId,
    /// Dimensionality of the response vectors.
    dimension: usize,
    /// Number of probes used during registration.
    probe_count: u32,
    /// Mean response vector (μ), length = dimension.
    mean: Vec<f64>,
    /// Inverse covariance matrix (Σ⁻¹), row-major, dimension × dimension.
    inv_covariance: Vec<f64>,
    /// SHA-256 commitment binding this fingerprint to the agent.
    commitment: [u8; 32],
}

impl CognoPrint {
    /// Creates a new CognoPrint fingerprint from registration data.
    ///
    /// # Arguments
    ///
    /// * `agent_id` — The agent being fingerprinted.
    /// * `dimension` — Dimensionality of response vectors.
    /// * `probe_count` — Number of probes used.
    /// * `mean` — Mean response vector (length must equal `dimension`).
    /// * `inv_covariance` — Inverse covariance matrix in row-major order
    ///   (length must equal `dimension * dimension`).
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `dimension` is 0.
    /// - `VCPError::InsufficientSamples` if `probe_count < dimension`.
    /// - `VCPError::CanonicalOverflow` if vector/matrix dimensions mismatch.
    /// - `VCPError::CanonicalNaN` if any value is NaN.
    pub fn new(
        agent_id: AgentId,
        dimension: usize,
        probe_count: u32,
        mean: Vec<f64>,
        inv_covariance: Vec<f64>,
    ) -> Result<Self, VCPError> {
        if dimension == 0 {
            return Err(VCPError::EmptyInput {
                operation: "cognoprint_registration",
            });
        }

        if (probe_count as usize) < dimension {
            return Err(VCPError::InsufficientSamples {
                operation: "cognoprint_registration",
                required: dimension,
                actual: probe_count as usize,
            });
        }

        if mean.len() != dimension {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "mean vector length {} != dimension {dimension}",
                    mean.len()
                ),
            });
        }

        let expected_cov_len = dimension * dimension;
        if inv_covariance.len() != expected_cov_len {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "inv_covariance length {} != dimension² {expected_cov_len}",
                    inv_covariance.len()
                ),
            });
        }

        // Reject NaN in any position.
        for (i, &v) in mean.iter().enumerate() {
            if v.is_nan() {
                return Err(VCPError::CanonicalNaN);
            }
            if v.is_infinite() {
                return Err(VCPError::CanonicalOverflow {
                    description: format!("mean[{i}] is infinite"),
                });
            }
        }

        for (i, &v) in inv_covariance.iter().enumerate() {
            if v.is_nan() {
                return Err(VCPError::CanonicalNaN);
            }
            if v.is_infinite() {
                return Err(VCPError::CanonicalOverflow {
                    description: format!("inv_covariance[{i}] is infinite"),
                });
            }
        }

        // Compute binding commitment.
        let commitment = compute_fingerprint_commitment(&agent_id, dimension, &mean, &inv_covariance);

        Ok(Self {
            agent_id,
            dimension,
            probe_count,
            mean,
            inv_covariance,
            commitment,
        })
    }

    /// Returns the agent ID this fingerprint belongs to.
    pub fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    /// Returns the response vector dimensionality.
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Returns the number of probes used during registration.
    pub fn probe_count(&self) -> u32 {
        self.probe_count
    }

    /// Returns the mean response vector.
    pub fn mean(&self) -> &[f64] {
        &self.mean
    }

    /// Returns the inverse covariance matrix (row-major).
    pub fn inv_covariance(&self) -> &[f64] {
        &self.inv_covariance
    }

    /// Returns the binding commitment hash.
    pub fn commitment(&self) -> &[u8; 32] {
        &self.commitment
    }
}

/// Computes the mean vector from a set of response vectors.
///
/// # Arguments
///
/// * `responses` — Slice of response vectors, all of the same length.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if `responses` is empty.
/// - `VCPError::CanonicalOverflow` if response vectors have inconsistent lengths.
pub fn compute_mean(responses: &[Vec<f64>]) -> Result<Vec<f64>, VCPError> {
    if responses.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "cognoprint_mean",
        });
    }

    let dim = responses[0].len();
    if dim == 0 {
        return Err(VCPError::EmptyInput {
            operation: "cognoprint_mean",
        });
    }

    for (i, r) in responses.iter().enumerate() {
        if r.len() != dim {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "response[{i}] length {} != expected {dim}",
                    r.len()
                ),
            });
        }
    }

    let n = responses.len() as f64;
    let mut mean = vec![0.0f64; dim];
    for response in responses {
        for (j, &val) in response.iter().enumerate() {
            mean[j] += val;
        }
    }
    for m in &mut mean {
        *m /= n;
    }

    Ok(mean)
}

/// Computes the covariance matrix from a set of response vectors and their mean.
///
/// Returns the covariance matrix in row-major order (dimension × dimension).
/// Uses Bessel's correction (divides by N-1).
///
/// # Arguments
///
/// * `responses` — Slice of response vectors.
/// * `mean` — The precomputed mean vector (from `compute_mean`).
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if fewer than 2 responses.
/// - `VCPError::CanonicalOverflow` if dimension mismatches.
pub fn compute_covariance(
    responses: &[Vec<f64>],
    mean: &[f64],
) -> Result<Vec<f64>, VCPError> {
    let n = responses.len();
    if n < 2 {
        return Err(VCPError::InsufficientSamples {
            operation: "cognoprint_covariance",
            required: 2,
            actual: n,
        });
    }

    let dim = mean.len();
    for (i, r) in responses.iter().enumerate() {
        if r.len() != dim {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "response[{i}] length {} != dimension {dim}",
                    r.len()
                ),
            });
        }
    }

    let mut cov = vec![0.0f64; dim * dim];
    for response in responses {
        for i in 0..dim {
            let di = response[i] - mean[i];
            for j in 0..dim {
                let dj = response[j] - mean[j];
                cov[i * dim + j] += di * dj;
            }
        }
    }

    // Bessel's correction: divide by N-1.
    let denom = (n - 1) as f64;
    for val in &mut cov {
        *val /= denom;
    }

    Ok(cov)
}

/// Inverts a symmetric positive-definite matrix using Cholesky decomposition.
///
/// Returns the inverse in row-major order. For CognoPrint, the covariance
/// matrix is always symmetric positive-definite (by construction from
/// sufficient independent probes with non-degenerate responses).
///
/// # Arguments
///
/// * `matrix` — Row-major square matrix (length = dim × dim).
/// * `dim` — Matrix dimension.
///
/// # Errors
///
/// - `VCPError::CanonicalOverflow` if the matrix is not positive-definite
///   (Cholesky fails) or dimensions mismatch.
pub fn invert_spd_matrix(matrix: &[f64], dim: usize) -> Result<Vec<f64>, VCPError> {
    if matrix.len() != dim * dim {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "matrix length {} != dim² {}",
                matrix.len(),
                dim * dim
            ),
        });
    }

    if dim == 0 {
        return Err(VCPError::EmptyInput {
            operation: "matrix_inversion",
        });
    }

    // Cholesky decomposition: A = L * L^T
    let mut l = vec![0.0f64; dim * dim];

    for i in 0..dim {
        for j in 0..=i {
            let mut sum = 0.0f64;
            for k in 0..j {
                sum += l[i * dim + k] * l[j * dim + k];
            }

            if i == j {
                let diag = matrix[i * dim + i] - sum;
                if diag <= 0.0 {
                    return Err(VCPError::CanonicalOverflow {
                        description: format!(
                            "matrix not positive-definite: diagonal element [{i},{i}] = {diag}"
                        ),
                    });
                }
                l[i * dim + j] = diag.sqrt();
            } else {
                l[i * dim + j] = (matrix[i * dim + j] - sum) / l[j * dim + j];
            }
        }
    }

    // Invert L (lower triangular).
    // For lower triangular L, L_inv[i][j] = -(sum_{k=j}^{i-1} L[i][k]*L_inv[k][j]) / L[i][i]
    let mut l_inv = vec![0.0f64; dim * dim];
    for i in 0..dim {
        l_inv[i * dim + i] = 1.0 / l[i * dim + i];
        for j in (0..i).rev() {
            let mut sum = 0.0f64;
            for k in j..i {
                sum += l[i * dim + k] * l_inv[k * dim + j];
            }
            l_inv[i * dim + j] = -sum / l[i * dim + i];
        }
    }

    // A⁻¹ = (L⁻¹)^T * L⁻¹
    let mut inv = vec![0.0f64; dim * dim];
    for i in 0..dim {
        for j in 0..dim {
            let mut sum = 0.0f64;
            for k in i.max(j)..dim {
                sum += l_inv[k * dim + i] * l_inv[k * dim + j];
            }
            inv[i * dim + j] = sum;
        }
    }

    Ok(inv)
}

/// Computes the SHA-256 commitment binding a fingerprint to an agent.
fn compute_fingerprint_commitment(
    agent_id: &AgentId,
    dimension: usize,
    mean: &[f64],
    inv_covariance: &[f64],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-COGNOPRINT/");
    hasher.update(agent_id.as_bytes());
    hasher.update((dimension as u32).to_le_bytes());
    for &v in mean {
        hasher.update(v.to_le_bytes());
    }
    for &v in inv_covariance {
        hasher.update(v.to_le_bytes());
    }
    let result = hasher.finalize();
    let mut commitment = [0u8; 32];
    commitment.copy_from_slice(&result);
    commitment
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent() -> AgentId {
        AgentId::new([1u8; 32]).unwrap()
    }

    #[test]
    fn cognoprint_creation_valid() {
        let mean = vec![1.0, 2.0, 3.0];
        // Identity matrix as inverse covariance (3×3).
        let inv_cov = vec![
            1.0, 0.0, 0.0,
            0.0, 1.0, 0.0,
            0.0, 0.0, 1.0,
        ];
        let cp = CognoPrint::new(test_agent(), 3, 10, mean.clone(), inv_cov).unwrap();
        assert_eq!(cp.dimension(), 3);
        assert_eq!(cp.probe_count(), 10);
        assert_eq!(cp.mean(), &mean[..]);
        assert_ne!(cp.commitment(), &[0u8; 32]);
    }

    #[test]
    fn cognoprint_rejects_zero_dimension() {
        let result = CognoPrint::new(test_agent(), 0, 5, vec![], vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_insufficient_probes() {
        let result = CognoPrint::new(test_agent(), 3, 2, vec![1.0, 2.0, 3.0], vec![0.0; 9]);
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_mean_dimension_mismatch() {
        let result = CognoPrint::new(test_agent(), 3, 5, vec![1.0, 2.0], vec![0.0; 9]);
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_covariance_dimension_mismatch() {
        let result = CognoPrint::new(test_agent(), 3, 5, vec![1.0, 2.0, 3.0], vec![0.0; 4]);
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_nan_in_mean() {
        let result = CognoPrint::new(
            test_agent(), 2, 5,
            vec![1.0, f64::NAN],
            vec![1.0, 0.0, 0.0, 1.0],
        );
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_nan_in_covariance() {
        let result = CognoPrint::new(
            test_agent(), 2, 5,
            vec![1.0, 2.0],
            vec![1.0, 0.0, f64::NAN, 1.0],
        );
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_rejects_infinity() {
        let result = CognoPrint::new(
            test_agent(), 2, 5,
            vec![f64::INFINITY, 2.0],
            vec![1.0, 0.0, 0.0, 1.0],
        );
        assert!(result.is_err());
    }

    #[test]
    fn cognoprint_commitment_deterministic() {
        let mean = vec![1.0, 2.0];
        let inv_cov = vec![1.0, 0.0, 0.0, 1.0];
        let cp1 = CognoPrint::new(test_agent(), 2, 5, mean.clone(), inv_cov.clone()).unwrap();
        let cp2 = CognoPrint::new(test_agent(), 2, 5, mean, inv_cov).unwrap();
        assert_eq!(cp1.commitment(), cp2.commitment());
    }

    #[test]
    fn compute_mean_basic() {
        let responses = vec![
            vec![1.0, 2.0, 3.0],
            vec![3.0, 4.0, 5.0],
        ];
        let mean = compute_mean(&responses).unwrap();
        assert!((mean[0] - 2.0).abs() < 1e-10);
        assert!((mean[1] - 3.0).abs() < 1e-10);
        assert!((mean[2] - 4.0).abs() < 1e-10);
    }

    #[test]
    fn compute_mean_empty_rejects() {
        assert!(compute_mean(&[]).is_err());
    }

    #[test]
    fn compute_mean_mismatched_dimensions() {
        let responses = vec![
            vec![1.0, 2.0],
            vec![3.0],
        ];
        assert!(compute_mean(&responses).is_err());
    }

    #[test]
    fn compute_covariance_basic() {
        // Two 2D vectors: (1,2) and (3,4).
        // Mean = (2, 3).
        // Cov[0,0] = ((1-2)^2 + (3-2)^2) / 1 = 2.0
        // Cov[1,1] = ((2-3)^2 + (4-3)^2) / 1 = 2.0
        // Cov[0,1] = Cov[1,0] = ((1-2)(2-3) + (3-2)(4-3)) / 1 = 2.0
        let responses = vec![
            vec![1.0, 2.0],
            vec![3.0, 4.0],
        ];
        let mean = compute_mean(&responses).unwrap();
        let cov = compute_covariance(&responses, &mean).unwrap();
        assert!((cov[0] - 2.0).abs() < 1e-10); // Cov[0,0]
        assert!((cov[3] - 2.0).abs() < 1e-10); // Cov[1,1]
        assert!((cov[1] - 2.0).abs() < 1e-10); // Cov[0,1]
        assert!((cov[2] - 2.0).abs() < 1e-10); // Cov[1,0]
    }

    #[test]
    fn compute_covariance_insufficient_samples() {
        let responses = vec![vec![1.0, 2.0]];
        let mean = compute_mean(&responses).unwrap();
        assert!(compute_covariance(&responses, &mean).is_err());
    }

    #[test]
    fn invert_identity_matrix() {
        let identity = vec![1.0, 0.0, 0.0, 1.0];
        let inv = invert_spd_matrix(&identity, 2).unwrap();
        assert!((inv[0] - 1.0).abs() < 1e-10);
        assert!((inv[1]).abs() < 1e-10);
        assert!((inv[2]).abs() < 1e-10);
        assert!((inv[3] - 1.0).abs() < 1e-10);
    }

    #[test]
    fn invert_diagonal_matrix() {
        // diag(4, 9) → inv = diag(0.25, 1/9)
        let mat = vec![4.0, 0.0, 0.0, 9.0];
        let inv = invert_spd_matrix(&mat, 2).unwrap();
        assert!((inv[0] - 0.25).abs() < 1e-10);
        assert!((inv[3] - 1.0 / 9.0).abs() < 1e-10);
    }

    #[test]
    fn invert_spd_roundtrip() {
        // Symmetric PD matrix: [[2, 1], [1, 3]]
        let mat = vec![2.0, 1.0, 1.0, 3.0];
        let inv = invert_spd_matrix(&mat, 2).unwrap();
        // A * A⁻¹ should be identity.
        let mut product = [0.0f64; 4];
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    product[i * 2 + j] += mat[i * 2 + k] * inv[k * 2 + j];
                }
            }
        }
        assert!((product[0] - 1.0).abs() < 1e-10);
        assert!((product[1]).abs() < 1e-10);
        assert!((product[2]).abs() < 1e-10);
        assert!((product[3] - 1.0).abs() < 1e-10);
    }

    #[test]
    fn invert_non_pd_fails() {
        // Not positive-definite: [[1, 2], [2, 1]] (eigenvalues: 3, -1).
        let mat = vec![1.0, 2.0, 2.0, 1.0];
        assert!(invert_spd_matrix(&mat, 2).is_err());
    }

    #[test]
    fn invert_empty_fails() {
        assert!(invert_spd_matrix(&[], 0).is_err());
    }

    #[test]
    fn invert_dimension_mismatch_fails() {
        assert!(invert_spd_matrix(&[1.0, 0.0, 0.0, 1.0], 3).is_err());
    }

    #[test]
    fn invert_3x3_spd() {
        // [[4, 2, 1], [2, 5, 3], [1, 3, 6]]
        let mat = vec![4.0, 2.0, 1.0, 2.0, 5.0, 3.0, 1.0, 3.0, 6.0];
        let inv = invert_spd_matrix(&mat, 3).unwrap();
        // Verify A * A⁻¹ ≈ I.
        for i in 0..3 {
            for j in 0..3 {
                let mut sum = 0.0f64;
                for k in 0..3 {
                    sum += mat[i * 3 + k] * inv[k * 3 + j];
                }
                let expected = if i == j { 1.0 } else { 0.0 };
                assert!(
                    (sum - expected).abs() < 1e-8,
                    "product[{i},{j}] = {sum}, expected {expected}"
                );
            }
        }
    }
}
