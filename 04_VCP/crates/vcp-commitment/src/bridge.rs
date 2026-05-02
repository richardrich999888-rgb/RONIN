//! Commitment bridge between SHA-256 and Poseidon hash domains.
//!
//! Provides a unified interface for creating commitments that can be
//! verified in both the classical (SHA-256) and ZK (Poseidon) domains.
//!
//! ## Architecture
//!
//! The bridge computes both hashes in parallel and stores both in the
//! `DualCommitment` struct. This allows:
//! - Classical verification: check the SHA-256 commitment.
//! - ZK verification: use the Poseidon commitment inside a circuit.
//! - Cross-domain binding: the dual commitment links both worlds.

use crate::domain_sha256::commit_sha256;
use crate::poseidon::PoseidonHasher;
use vcp_types::errors::VCPError;

/// A commitment that exists in both the SHA-256 and Poseidon domains.
///
/// This enables verification in classical contexts (SHA-256) and ZK
/// contexts (Poseidon) while maintaining a cryptographic link between both.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DualCommitment {
    /// The SHA-256 domain-separated commitment.
    sha256_commitment: [u8; 32],
    /// The Poseidon commitment (for ZK circuits).
    poseidon_commitment: [u8; 32],
    /// The domain this commitment was created under.
    domain: String,
}

impl DualCommitment {
    /// Returns the SHA-256 commitment.
    pub fn sha256(&self) -> &[u8; 32] {
        &self.sha256_commitment
    }

    /// Returns the Poseidon commitment.
    pub fn poseidon(&self) -> &[u8; 32] {
        &self.poseidon_commitment
    }

    /// Returns the domain.
    pub fn domain(&self) -> &str {
        &self.domain
    }
}

/// Creates a dual commitment over the given data.
///
/// Computes both SHA-256 (domain-separated) and Poseidon commitments.
///
/// # Arguments
///
/// * `domain` — A valid VCP commitment domain.
/// * `data` — The data to commit to.
/// * `poseidon` — The Poseidon hasher implementation to use.
///
/// # Errors
///
/// Returns `VCPError::InvalidDomain` if the domain is not valid.
pub fn create_dual_commitment(
    domain: &str,
    data: &[u8],
    poseidon: &dyn PoseidonHasher,
) -> Result<DualCommitment, VCPError> {
    let sha256_commitment = commit_sha256(domain, data)?;
    let poseidon_commitment = poseidon.hash(&[domain.as_bytes(), data]);

    Ok(DualCommitment {
        sha256_commitment,
        poseidon_commitment,
        domain: domain.to_string(),
    })
}

/// Verifies that a dual commitment is consistent.
///
/// Recomputes both commitments and checks they match the stored values.
///
/// # Arguments
///
/// * `commitment` — The dual commitment to verify.
/// * `data` — The original data.
/// * `poseidon` — The Poseidon hasher implementation.
///
/// # Errors
///
/// Returns `VCPError::InvalidDomain` if the domain is not valid.
/// Returns `VCPError::CommitmentMismatch` if either commitment doesn't match.
pub fn verify_dual_commitment(
    commitment: &DualCommitment,
    data: &[u8],
    poseidon: &dyn PoseidonHasher,
) -> Result<bool, VCPError> {
    let expected_sha256 = commit_sha256(&commitment.domain, data)?;
    if expected_sha256 != commitment.sha256_commitment {
        return Ok(false);
    }

    let expected_poseidon = poseidon.hash(&[commitment.domain.as_bytes(), data]);
    if expected_poseidon != commitment.poseidon_commitment {
        return Ok(false);
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature = "production-poseidon"))]
    use crate::poseidon::StubPoseidonHasher;

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_creation() {
        let poseidon = StubPoseidonHasher::new();
        let dc = create_dual_commitment("input", b"test data", &poseidon).unwrap();
        assert_ne!(dc.sha256(), &[0u8; 32]);
        assert_ne!(dc.poseidon(), &[0u8; 32]);
        assert_eq!(dc.domain(), "input");
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_sha256_matches_standalone() {
        let poseidon = StubPoseidonHasher::new();
        let dc = create_dual_commitment("model", b"weights", &poseidon).unwrap();
        let standalone = commit_sha256("model", b"weights").unwrap();
        assert_eq!(dc.sha256(), &standalone);
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_verification() {
        let poseidon = StubPoseidonHasher::new();
        let dc = create_dual_commitment("output", b"result", &poseidon).unwrap();
        assert!(verify_dual_commitment(&dc, b"result", &poseidon).unwrap());
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_verification_fails_wrong_data() {
        let poseidon = StubPoseidonHasher::new();
        let dc = create_dual_commitment("output", b"result", &poseidon).unwrap();
        assert!(!verify_dual_commitment(&dc, b"wrong", &poseidon).unwrap());
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_invalid_domain() {
        let poseidon = StubPoseidonHasher::new();
        let result = create_dual_commitment("bad_domain", b"data", &poseidon);
        assert!(result.is_err());
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn sha256_and_poseidon_differ() {
        let poseidon = StubPoseidonHasher::new();
        let dc = create_dual_commitment("input", b"data", &poseidon).unwrap();
        // SHA-256 and Poseidon should produce different hashes
        assert_ne!(dc.sha256(), dc.poseidon());
    }

    #[test]
    #[cfg(not(feature = "production-poseidon"))]
    fn dual_commitment_deterministic() {
        let poseidon = StubPoseidonHasher::new();
        let dc1 = create_dual_commitment("checkpoint", b"state", &poseidon).unwrap();
        let dc2 = create_dual_commitment("checkpoint", b"state", &poseidon).unwrap();
        assert_eq!(dc1, dc2);
    }
}
