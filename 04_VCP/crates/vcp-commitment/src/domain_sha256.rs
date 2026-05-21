//! Domain-separated SHA-256 commitment scheme.
//!
//! Implements the VCP commitment function (Section 5):
//! ```text
//! domain_tag = SHA-256("VCP/0.2/" || domain || "/" || len(domain) as u8)
//! commitment = SHA-256(domain_tag || data)
//! ```
//!
//! Domain separation ensures that commitments over different data types
//! (inputs, outputs, models, etc.) are cryptographically isolated, even
//! if the underlying data bytes are identical.
//!
//! ## Security Properties
//!
//! - **Binding**: Given `commit(d, x)`, it is computationally infeasible to
//!   find `x' ≠ x` such that `commit(d, x') == commit(d, x)` (SHA-256 collision resistance).
//! - **Domain isolation**: `commit(d1, x) ≠ commit(d2, x)` for `d1 ≠ d2` with overwhelming
//!   probability (distinct domain tags produce independent hash chains).
//! - **Deterministic**: Same `(domain, data)` always produces the same commitment.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;

/// The set of valid commitment domains.
///
/// Only these exact strings are accepted. Any other domain returns `Err(InvalidDomain)`.
/// This is a closed set — adding domains requires a protocol version bump.
const VALID_DOMAINS: &[&str] = &[
    "input",
    "output",
    "model",
    "config",
    "checkpoint",
    "activation",
    "entropy",
    "fingerprint",
    "temporal",
    "tee_report",
    "trace",
    "step",
    "proof",
];

/// Computes a domain-separated SHA-256 commitment.
///
/// Implements the VCP commitment function:
/// ```text
/// domain_tag = SHA-256("VCP/0.2/" || domain || "/" || len(domain) as u8)
/// commitment = SHA-256(domain_tag || data)
/// ```
///
/// # Arguments
///
/// * `domain` — One of the valid VCP commitment domains.
/// * `data` — Arbitrary byte data to commit to.
///
/// # Returns
///
/// The 32-byte SHA-256 commitment.
///
/// # Errors
///
/// Returns `VCPError::InvalidDomain` if `domain` is not in the valid set.
///
/// # Example
///
/// ```
/// use vcp_commitment::domain_sha256::commit_sha256;
/// let commitment = commit_sha256("input", b"hello world").unwrap();
/// assert_eq!(commitment.len(), 32);
/// ```
pub fn commit_sha256(domain: &str, data: &[u8]) -> Result<[u8; 32], VCPError> {
    if !VALID_DOMAINS.contains(&domain) {
        return Err(VCPError::InvalidDomain {
            domain: domain.to_string(),
        });
    }

    // Step 1: Compute domain tag.
    // domain_tag = SHA-256("VCP/0.2/" || domain || "/" || len(domain) as u8)
    let domain_tag = {
        let mut hasher = Sha256::new();
        hasher.update(b"VCP/0.2/");
        hasher.update(domain.as_bytes());
        hasher.update(b"/");
        hasher.update([domain.len() as u8]);
        let result = hasher.finalize();
        let mut tag = [0u8; 32];
        tag.copy_from_slice(&result);
        tag
    };

    // Step 2: Compute commitment.
    // commitment = SHA-256(domain_tag || data)
    let mut hasher = Sha256::new();
    hasher.update(domain_tag);
    hasher.update(data);
    let result = hasher.finalize();
    let mut commitment = [0u8; 32];
    commitment.copy_from_slice(&result);

    Ok(commitment)
}

/// Verifies that a commitment matches the expected value for the given domain and data.
///
/// # Arguments
///
/// * `domain` — The commitment domain.
/// * `data` — The data that was committed to.
/// * `expected` — The expected commitment value.
///
/// # Returns
///
/// `Ok(true)` if the commitment matches, `Ok(false)` if it doesn't.
///
/// # Errors
///
/// Returns `VCPError::InvalidDomain` if the domain is not valid.
pub fn verify_commitment(
    domain: &str,
    data: &[u8],
    expected: &[u8; 32],
) -> Result<bool, VCPError> {
    let computed = commit_sha256(domain, data)?;
    Ok(computed == *expected)
}

/// Returns the list of valid commitment domains.
///
/// Useful for validation and documentation.
pub fn valid_domains() -> &'static [&'static str] {
    VALID_DOMAINS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_sha256_deterministic() {
        let c1 = commit_sha256("input", b"hello").unwrap();
        let c2 = commit_sha256("input", b"hello").unwrap();
        assert_eq!(c1, c2);
    }

    #[test]
    fn commit_sha256_deterministic_1000x() {
        let baseline = commit_sha256("input", b"test data").unwrap();
        for _ in 0..1000 {
            let c = commit_sha256("input", b"test data").unwrap();
            assert_eq!(c, baseline);
        }
    }

    #[test]
    fn domain_separation_different_domains() {
        let c_input = commit_sha256("input", b"same data").unwrap();
        let c_output = commit_sha256("output", b"same data").unwrap();
        assert_ne!(c_input, c_output, "different domains must produce different commitments");
    }

    #[test]
    fn domain_separation_all_pairs() {
        let data = b"test";
        let domains = valid_domains();
        let commitments: Vec<[u8; 32]> = domains
            .iter()
            .map(|d| commit_sha256(d, data).unwrap())
            .collect();

        for i in 0..commitments.len() {
            for j in (i + 1)..commitments.len() {
                assert_ne!(
                    commitments[i], commitments[j],
                    "domains '{}' and '{}' produced same commitment",
                    domains[i], domains[j]
                );
            }
        }
    }

    #[test]
    fn different_data_same_domain() {
        let c1 = commit_sha256("input", b"data A").unwrap();
        let c2 = commit_sha256("input", b"data B").unwrap();
        assert_ne!(c1, c2);
    }

    #[test]
    fn invalid_domain_rejected() {
        let result = commit_sha256("evil_domain", b"data");
        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            VCPError::InvalidDomain { .. }
        ));
    }

    #[test]
    fn invalid_domain_empty_string() {
        assert!(commit_sha256("", b"data").is_err());
    }

    #[test]
    fn invalid_domain_close_match() {
        // "Input" (capital I) is not "input"
        assert!(commit_sha256("Input", b"data").is_err());
        assert!(commit_sha256("input ", b"data").is_err());
        assert!(commit_sha256(" input", b"data").is_err());
    }

    #[test]
    fn empty_data_produces_valid_commitment() {
        let c = commit_sha256("input", b"").unwrap();
        assert_ne!(c, [0u8; 32]);
    }

    #[test]
    fn all_valid_domains_produce_commitments() {
        for domain in valid_domains() {
            let result = commit_sha256(domain, b"data");
            assert!(result.is_ok(), "domain '{domain}' should be valid");
        }
    }

    #[test]
    fn verify_commitment_match() {
        let commitment = commit_sha256("model", b"weights").unwrap();
        assert!(verify_commitment("model", b"weights", &commitment).unwrap());
    }

    #[test]
    fn verify_commitment_mismatch() {
        let commitment = commit_sha256("model", b"weights_v1").unwrap();
        assert!(!verify_commitment("model", b"weights_v2", &commitment).unwrap());
    }

    #[test]
    fn verify_commitment_wrong_domain() {
        let commitment = commit_sha256("model", b"data").unwrap();
        assert!(!verify_commitment("input", b"data", &commitment).unwrap());
    }

    #[test]
    fn commitment_length_always_32() {
        for domain in valid_domains() {
            let c = commit_sha256(domain, b"any data here").unwrap();
            assert_eq!(c.len(), 32);
        }
    }

    #[test]
    fn large_data_commitment() {
        let large_data = vec![0xABu8; 1_000_000];
        let c = commit_sha256("input", &large_data).unwrap();
        assert_ne!(c, [0u8; 32]);
    }
}
