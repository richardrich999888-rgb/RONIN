//! CognoPrint end-to-end verification.
//!
//! Ties together the challenge, response, fingerprint, and Mahalanobis distance
//! into a complete verification result. Implements Section 7.3 of the VCP spec.
//!
//! ## Verification Algorithm
//!
//! 1. Check challenge/response binding (challenge_id, nonce match).
//! 2. Check response count matches challenge probe count.
//! 3. Check response dimensions match fingerprint dimension.
//! 4. Compute average Mahalanobis distance across all challenged probes.
//! 5. Compare distance against configured threshold.
//! 6. Emit `CognoPrintVerification` with accept/reject and supporting data.

use crate::challenge::{CognoPrintChallenge, CognoPrintResponse};
use crate::fingerprint::CognoPrint;
use crate::mahalanobis::average_mahalanobis_distance;
use vcp_types::errors::VCPError;

/// Result of a CognoPrint verification.
///
/// Contains the computed distance, threshold comparison, and metadata
/// for audit logging.
#[derive(Debug, Clone, PartialEq)]
pub struct CognoPrintVerification {
    /// Whether the verification passed (distance < threshold).
    accepted: bool,
    /// The computed average Mahalanobis distance.
    distance: f64,
    /// The configured distance threshold.
    threshold: f64,
    /// Number of probes in the challenge.
    num_probes: usize,
    /// The fingerprint dimension.
    dimension: usize,
    /// The challenge ID that was verified.
    challenge_id: [u8; 32],
}

impl CognoPrintVerification {
    /// Returns whether the verification was accepted.
    pub fn accepted(&self) -> bool {
        self.accepted
    }

    /// Returns the computed Mahalanobis distance.
    pub fn distance(&self) -> f64 {
        self.distance
    }

    /// Returns the configured threshold.
    pub fn threshold(&self) -> f64 {
        self.threshold
    }

    /// Returns the number of probes in the challenge.
    pub fn num_probes(&self) -> usize {
        self.num_probes
    }

    /// Returns the fingerprint dimension.
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Returns the challenge ID that was verified.
    pub fn challenge_id(&self) -> &[u8; 32] {
        &self.challenge_id
    }
}

/// Verifies a CognoPrint challenge response against a registered fingerprint.
///
/// # Arguments
///
/// * `fingerprint` — The registered CognoPrint fingerprint.
/// * `challenge` — The challenge that was issued.
/// * `response` — The model's response to the challenge.
/// * `threshold` — Maximum acceptable Mahalanobis distance.
///
/// # Returns
///
/// A `CognoPrintVerification` containing the accept/reject decision and metrics.
///
/// # Errors
///
/// - `VCPError::CognoPrintNonceMismatch` if the response nonce doesn't match.
/// - `VCPError::CognoPrintChallengeIdMismatch` if challenge IDs don't match.
/// - `VCPError::CanonicalOverflow` if response counts or dimensions mismatch.
/// - `VCPError::CognoPrintDistanceExceeded` if distance exceeds threshold
///   (returned as error for fail-closed semantics when the caller needs it).
pub fn verify_cognoprint(
    fingerprint: &CognoPrint,
    challenge: &CognoPrintChallenge,
    response: &CognoPrintResponse,
    threshold: f64,
) -> Result<CognoPrintVerification, VCPError> {
    // Step 1: Verify nonce freshness.
    if response.nonce() != challenge.nonce() {
        return Err(VCPError::CognoPrintNonceMismatch);
    }

    // Step 2: Verify challenge ID binding.
    if response.challenge_id() != challenge.challenge_id() {
        return Err(VCPError::CognoPrintChallengeIdMismatch);
    }

    // Step 3: Verify response count matches challenge probe count.
    if response.responses().len() != challenge.probe_indices().len() {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "response count {} != challenge probe count {}",
                response.responses().len(),
                challenge.probe_indices().len(),
            ),
        });
    }

    // Step 4: Verify response dimensions match fingerprint.
    let dim = fingerprint.dimension();
    for (i, resp) in response.responses().iter().enumerate() {
        if resp.len() != dim {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "response[{i}] dimension {} != fingerprint dimension {dim}",
                    resp.len(),
                ),
            });
        }
    }

    // Step 5: Compute average Mahalanobis distance.
    let distance = average_mahalanobis_distance(
        response.responses(),
        fingerprint.mean(),
        fingerprint.inv_covariance(),
        dim,
    )?;

    let accepted = distance < threshold;

    Ok(CognoPrintVerification {
        accepted,
        distance,
        threshold,
        num_probes: challenge.probe_indices().len(),
        dimension: dim,
        challenge_id: *challenge.challenge_id(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::challenge::{CognoPrintChallenge, CognoPrintResponse};
    use crate::fingerprint::CognoPrint;
    use vcp_types::identifiers::AgentId;

    fn test_agent() -> AgentId {
        AgentId::new([1u8; 32]).unwrap()
    }

    fn simple_fingerprint() -> CognoPrint {
        // 2D fingerprint, identity covariance, mean at (0, 0).
        CognoPrint::new(
            test_agent(),
            2,     // dimension
            5,     // probe_count
            vec![0.0, 0.0],
            vec![1.0, 0.0, 0.0, 1.0],
        ).unwrap()
    }

    fn simple_challenge() -> CognoPrintChallenge {
        CognoPrintChallenge::new(
            test_agent(),
            [0xAA; 32],
            vec![0, 1],
            5,
        ).unwrap()
    }

    #[test]
    fn verify_accept_close_to_mean() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![0.1, 0.1], vec![-0.1, -0.1]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0).unwrap();
        assert!(result.accepted());
        assert!(result.distance() < 3.0);
        assert_eq!(result.num_probes(), 2);
        assert_eq!(result.dimension(), 2);
    }

    #[test]
    fn verify_reject_far_from_mean() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![100.0, 100.0], vec![100.0, 100.0]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0).unwrap();
        assert!(!result.accepted());
        assert!(result.distance() > 3.0);
    }

    #[test]
    fn verify_nonce_mismatch() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            [0xBB; 32], // Wrong nonce.
            vec![vec![0.0, 0.0], vec![0.0, 0.0]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0);
        assert!(matches!(result, Err(VCPError::CognoPrintNonceMismatch)));
    }

    #[test]
    fn verify_challenge_id_mismatch() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            [0xFF; 32], // Wrong challenge ID.
            *ch.nonce(),
            vec![vec![0.0, 0.0], vec![0.0, 0.0]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0);
        assert!(matches!(result, Err(VCPError::CognoPrintChallengeIdMismatch)));
    }

    #[test]
    fn verify_response_count_mismatch() {
        let fp = simple_fingerprint();
        let ch = simple_challenge(); // Expects 2 responses.
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![0.0, 0.0]], // Only 1 response.
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0);
        assert!(result.is_err());
    }

    #[test]
    fn verify_dimension_mismatch() {
        let fp = simple_fingerprint(); // 2D.
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![0.0, 0.0, 0.0], vec![0.0, 0.0, 0.0]], // 3D, not 2D.
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0);
        assert!(result.is_err());
    }

    #[test]
    fn verify_exact_mean_distance_zero() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![0.0, 0.0], vec![0.0, 0.0]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 3.0).unwrap();
        assert!(result.accepted());
        assert!(result.distance() < 1e-10);
    }

    #[test]
    fn verification_result_fields() {
        let fp = simple_fingerprint();
        let ch = simple_challenge();
        let resp = CognoPrintResponse::new(
            *ch.challenge_id(),
            *ch.nonce(),
            vec![vec![1.0, 0.0], vec![0.0, 1.0]],
        ).unwrap();

        let result = verify_cognoprint(&fp, &ch, &resp, 10.0).unwrap();
        assert!(result.accepted());
        assert!(result.distance() > 0.0);
        assert_eq!(result.threshold(), 10.0);
        assert_eq!(result.challenge_id(), ch.challenge_id());
    }
}
