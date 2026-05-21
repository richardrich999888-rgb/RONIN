//! CognoPrint challenge generation and response handling.
//!
//! A challenge selects a subset of probe indices from the registered fingerprint
//! and includes a cryptographic nonce for freshness. The model under test must
//! produce responses that are statistically consistent with the registered mean
//! and covariance.
//!
//! ## Challenge Protocol (Section 7.2)
//!
//! 1. Verifier generates a random nonce (32 bytes).
//! 2. Verifier selects `num_challenge_probes` probe indices (subset of registration probes).
//! 3. Model produces response vectors for the selected probes.
//! 4. Verifier checks Mahalanobis distance against registered fingerprint.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::AgentId;

/// A CognoPrint challenge issued to a model for identity verification.
///
/// Contains the probe indices to re-execute and a freshness nonce.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CognoPrintChallenge {
    /// Unique challenge identifier (SHA-256 of nonce + agent_id + indices).
    challenge_id: [u8; 32],
    /// The agent being challenged.
    agent_id: AgentId,
    /// Cryptographic nonce for challenge freshness (prevents replay).
    nonce: [u8; 32],
    /// Probe indices to re-execute (subset of 0..probe_count).
    probe_indices: Vec<u32>,
}

impl CognoPrintChallenge {
    /// Creates a new challenge for the given agent.
    ///
    /// # Arguments
    ///
    /// * `agent_id` — The agent being challenged.
    /// * `nonce` — 32-byte random nonce (caller provides randomness).
    /// * `probe_indices` — Subset of probe indices to challenge.
    /// * `max_probe_index` — Maximum valid probe index (exclusive).
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `probe_indices` is empty.
    /// - `VCPError::CanonicalOverflow` if any index >= `max_probe_index`.
    pub fn new(
        agent_id: AgentId,
        nonce: [u8; 32],
        probe_indices: Vec<u32>,
        max_probe_index: u32,
    ) -> Result<Self, VCPError> {
        if probe_indices.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "cognoprint_challenge",
            });
        }

        for &idx in &probe_indices {
            if idx >= max_probe_index {
                return Err(VCPError::CanonicalOverflow {
                    description: format!(
                        "probe index {idx} >= max {max_probe_index}"
                    ),
                });
            }
        }

        let challenge_id = compute_challenge_id(&agent_id, &nonce, &probe_indices);

        Ok(Self {
            challenge_id,
            agent_id,
            nonce,
            probe_indices,
        })
    }

    /// Returns the challenge identifier.
    pub fn challenge_id(&self) -> &[u8; 32] {
        &self.challenge_id
    }

    /// Returns the agent being challenged.
    pub fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    /// Returns the challenge nonce.
    pub fn nonce(&self) -> &[u8; 32] {
        &self.nonce
    }

    /// Returns the probe indices to re-execute.
    pub fn probe_indices(&self) -> &[u32] {
        &self.probe_indices
    }
}

/// A response to a CognoPrint challenge.
///
/// Contains the model's response vectors for the challenged probe indices,
/// bound to the challenge via nonce and challenge ID.
#[derive(Debug, Clone, PartialEq)]
pub struct CognoPrintResponse {
    /// The challenge ID this response answers.
    challenge_id: [u8; 32],
    /// Echo of the challenge nonce (for freshness verification).
    nonce: [u8; 32],
    /// Response vectors, one per challenged probe index.
    /// `responses[i]` is the response to `probe_indices[i]`.
    responses: Vec<Vec<f64>>,
}

impl CognoPrintResponse {
    /// Creates a new challenge response.
    ///
    /// # Arguments
    ///
    /// * `challenge_id` — The challenge being answered.
    /// * `nonce` — Must match the challenge nonce.
    /// * `responses` — Response vectors, one per challenged probe.
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `responses` is empty.
    /// - `VCPError::CanonicalNaN` if any response value is NaN.
    pub fn new(
        challenge_id: [u8; 32],
        nonce: [u8; 32],
        responses: Vec<Vec<f64>>,
    ) -> Result<Self, VCPError> {
        if responses.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "cognoprint_response",
            });
        }

        // Validate no NaN/Inf values.
        for (i, response) in responses.iter().enumerate() {
            for (j, &val) in response.iter().enumerate() {
                if val.is_nan() {
                    return Err(VCPError::CanonicalNaN);
                }
                if val.is_infinite() {
                    return Err(VCPError::CanonicalOverflow {
                        description: format!("response[{i}][{j}] is infinite"),
                    });
                }
            }
        }

        Ok(Self {
            challenge_id,
            nonce,
            responses,
        })
    }

    /// Returns the challenge ID this response answers.
    pub fn challenge_id(&self) -> &[u8; 32] {
        &self.challenge_id
    }

    /// Returns the echoed nonce.
    pub fn nonce(&self) -> &[u8; 32] {
        &self.nonce
    }

    /// Returns the response vectors.
    pub fn responses(&self) -> &[Vec<f64>] {
        &self.responses
    }
}

/// Computes the challenge ID from its components.
fn compute_challenge_id(
    agent_id: &AgentId,
    nonce: &[u8; 32],
    probe_indices: &[u32],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-CHALLENGE/");
    hasher.update(nonce);
    hasher.update(agent_id.as_bytes());
    for &idx in probe_indices {
        hasher.update(idx.to_le_bytes());
    }
    let result = hasher.finalize();
    let mut id = [0u8; 32];
    id.copy_from_slice(&result);
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent() -> AgentId {
        AgentId::new([1u8; 32]).unwrap()
    }

    #[test]
    fn challenge_creation_valid() {
        let challenge = CognoPrintChallenge::new(
            test_agent(),
            [0xAA; 32],
            vec![0, 1, 5],
            10,
        ).unwrap();
        assert_eq!(challenge.probe_indices(), &[0, 1, 5]);
        assert_eq!(challenge.nonce(), &[0xAA; 32]);
        assert_ne!(challenge.challenge_id(), &[0u8; 32]);
    }

    #[test]
    fn challenge_rejects_empty_indices() {
        let result = CognoPrintChallenge::new(
            test_agent(),
            [0xAA; 32],
            vec![],
            10,
        );
        assert!(result.is_err());
    }

    #[test]
    fn challenge_rejects_out_of_range_index() {
        let result = CognoPrintChallenge::new(
            test_agent(),
            [0xAA; 32],
            vec![0, 1, 10], // 10 >= max 10
            10,
        );
        assert!(result.is_err());
    }

    #[test]
    fn challenge_id_deterministic() {
        let c1 = CognoPrintChallenge::new(
            test_agent(),
            [0xBB; 32],
            vec![0, 2, 4],
            10,
        ).unwrap();
        let c2 = CognoPrintChallenge::new(
            test_agent(),
            [0xBB; 32],
            vec![0, 2, 4],
            10,
        ).unwrap();
        assert_eq!(c1.challenge_id(), c2.challenge_id());
    }

    #[test]
    fn challenge_id_differs_with_different_nonce() {
        let c1 = CognoPrintChallenge::new(
            test_agent(),
            [0xAA; 32],
            vec![0],
            10,
        ).unwrap();
        let c2 = CognoPrintChallenge::new(
            test_agent(),
            [0xBB; 32],
            vec![0],
            10,
        ).unwrap();
        assert_ne!(c1.challenge_id(), c2.challenge_id());
    }

    #[test]
    fn response_creation_valid() {
        let response = CognoPrintResponse::new(
            [0xAA; 32],
            [0xBB; 32],
            vec![vec![1.0, 2.0], vec![3.0, 4.0]],
        ).unwrap();
        assert_eq!(response.responses().len(), 2);
        assert_eq!(response.challenge_id(), &[0xAA; 32]);
    }

    #[test]
    fn response_rejects_empty() {
        let result = CognoPrintResponse::new(
            [0xAA; 32],
            [0xBB; 32],
            vec![],
        );
        assert!(result.is_err());
    }

    #[test]
    fn response_rejects_nan() {
        let result = CognoPrintResponse::new(
            [0xAA; 32],
            [0xBB; 32],
            vec![vec![1.0, f64::NAN]],
        );
        assert!(result.is_err());
    }

    #[test]
    fn response_rejects_infinity() {
        let result = CognoPrintResponse::new(
            [0xAA; 32],
            [0xBB; 32],
            vec![vec![f64::INFINITY]],
        );
        assert!(result.is_err());
    }
}
