//! Safety rules for AI-QBFT (SLST S-parameters).
//!
//! This module enforces invariants that MUST hold regardless of AI behavior,
//! network conditions, or Byzantine faults (up to f).
//!
//! ## Safety Invariants
//!
//! 1. **No two blocks finalized at same height**: The quorum intersection property
//!    ensures that any two commit quorums share at least one honest validator,
//!    who would never sign conflicting commits.
//!
//! 2. **Every transition requires signature verification**: RULE 2.
//!    No unsigned message can trigger a state transition.
//!
//! 3. **AI compromise cannot violate safety**: SLST enforcement means AI only
//!    controls L-parameters (leader, timeout, alpha, reputation). The S-parameters
//!    (quorum, commit rules, signatures) are in compiled Rust code with no AI pathway.
//!
//! 4. **Quorum intersection with f failures**: For n >= 3f+1 and quorum = 2f+1,
//!    any two quorums overlap in f+1 members, at least one of which is honest.

use crate::quorum;
use aiqbft_types::config::SafetyParams;
use aiqbft_types::crypto::Hash256;
use aiqbft_types::validator::ValidatorId;

/// Safety violation detected by the safety checker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SafetyViolation {
    /// Two different blocks were finalized at the same height.
    ConflictingFinalization {
        height: u64,
        block_hash_a: Hash256,
        block_hash_b: Hash256,
    },
    /// Insufficient signatures on a commit certificate.
    InsufficientCommitSignatures {
        height: u64,
        required: usize,
        got: usize,
    },
    /// A signer is not in the validator set.
    InvalidSigner { height: u64, signer: ValidatorId },
    /// Duplicate signatures from the same validator in a certificate.
    DuplicateSignerInCertificate { height: u64, signer: ValidatorId },
    /// The quorum intersection property does not hold for the given parameters.
    QuorumIntersectionViolation {
        validator_count: usize,
        max_byzantine: usize,
    },
}

/// The safety checker maintains a log of finalized block hashes per height
/// and enforces all S-parameter invariants.
#[derive(Clone, Debug)]
pub struct SafetyChecker {
    /// Safety parameters (immutable after genesis).
    params: SafetyParams,
    /// Map of height -> finalized block hash. Used to detect conflicting finalizations.
    finalized_blocks: Vec<(u64, Hash256)>,
}

impl SafetyChecker {
    /// Create a new safety checker with the given parameters.
    ///
    /// # Arguments
    ///
    /// * `params` - Safety parameters from genesis configuration.
    ///
    /// # Returns
    ///
    /// A new `SafetyChecker`, or `Err` if the parameters violate quorum intersection.
    pub fn new(params: SafetyParams) -> Result<Self, SafetyViolation> {
        // Verify quorum intersection holds for these parameters.
        if !quorum::verify_quorum_intersection(params.validator_count, params.max_byzantine) {
            return Err(SafetyViolation::QuorumIntersectionViolation {
                validator_count: params.validator_count,
                max_byzantine: params.max_byzantine,
            });
        }

        Ok(Self {
            params,
            finalized_blocks: Vec::new(),
        })
    }

    /// Record a finalized block and check for conflicting finalizations.
    ///
    /// # Arguments
    ///
    /// * `height` - The block height being finalized.
    /// * `block_hash` - Hash of the finalized block.
    ///
    /// # Returns
    ///
    /// `Ok(())` if no conflict, `Err(SafetyViolation)` if a different block
    /// was already finalized at this height.
    pub fn record_finalization(
        &mut self,
        height: u64,
        block_hash: Hash256,
    ) -> Result<(), SafetyViolation> {
        // Check for conflicting finalization at the same height.
        for (h, hash) in &self.finalized_blocks {
            if *h == height && *hash != block_hash {
                return Err(SafetyViolation::ConflictingFinalization {
                    height,
                    block_hash_a: *hash,
                    block_hash_b: block_hash,
                });
            }
        }

        // Record the finalization.
        self.finalized_blocks.push((height, block_hash));
        Ok(())
    }

    /// Verify a commit certificate has sufficient valid signatures.
    ///
    /// This does NOT verify the cryptographic signatures themselves (that's the
    /// crypto port's job). It checks:
    /// 1. At least 2f+1 signatures present.
    /// 2. All signers are committee members.
    /// 3. No duplicate signers.
    ///
    /// # Arguments
    ///
    /// * `height` - Block height of the certificate.
    /// * `signers` - List of (validator_id) who signed.
    /// * `committee_ids` - Set of valid validator IDs for the committee.
    ///
    /// # Returns
    ///
    /// `Ok(())` if the certificate structure is valid, `Err(SafetyViolation)` otherwise.
    pub fn verify_certificate_structure(
        &self,
        height: u64,
        signers: &[ValidatorId],
        committee_ids: &[ValidatorId],
    ) -> Result<(), SafetyViolation> {
        // Check minimum signature count.
        if signers.len() < self.params.quorum_threshold {
            return Err(SafetyViolation::InsufficientCommitSignatures {
                height,
                required: self.params.quorum_threshold,
                got: signers.len(),
            });
        }

        // Check all signers are committee members.
        for signer in signers {
            if !committee_ids.contains(signer) {
                return Err(SafetyViolation::InvalidSigner {
                    height,
                    signer: signer.clone(),
                });
            }
        }

        // Check no duplicate signers.
        let mut seen = Vec::new();
        for signer in signers {
            if seen.contains(signer) {
                return Err(SafetyViolation::DuplicateSignerInCertificate {
                    height,
                    signer: signer.clone(),
                });
            }
            seen.push(signer.clone());
        }

        Ok(())
    }

    /// Verify the quorum intersection property holds for current parameters.
    ///
    /// This is a runtime assertion that the fundamental BFT safety assumption
    /// (n >= 3f+1) is maintained.
    pub fn verify_quorum_intersection(&self) -> bool {
        quorum::verify_quorum_intersection(self.params.validator_count, self.params.max_byzantine)
    }

    /// Get the safety parameters.
    pub fn params(&self) -> &SafetyParams {
        &self.params
    }

    /// Check if a given height has been finalized.
    pub fn is_height_finalized(&self, height: u64) -> bool {
        self.finalized_blocks.iter().any(|(h, _)| *h == height)
    }

    /// Get the finalized block hash at a given height, if any.
    pub fn finalized_hash_at(&self, height: u64) -> Option<Hash256> {
        self.finalized_blocks
            .iter()
            .find(|(h, _)| *h == height)
            .map(|(_, hash)| *hash)
    }
}

/// Verify that AI compromise cannot violate safety.
///
/// This is a compile-time proof by construction: the AI service can only
/// affect L-parameters through the typed gRPC interface. S-parameters
/// (quorum thresholds, commit rules, signature verification) are hardcoded
/// in Rust and have no AI code path.
///
/// This function verifies the runtime invariants:
/// 1. quorum_threshold == ceil((n + f + 1) / 2)
/// 2. max_byzantine == floor((validator_count - 1) / 3)
/// 3. commit_threshold == quorum_threshold
///
/// # Returns
///
/// `true` if all safety parameter invariants hold.
pub fn verify_safety_parameter_integrity(params: &SafetyParams) -> bool {
    let expected_f = (params.validator_count - 1) / 3;
    // ceil((n + f + 1) / 2) = (n + f + 2) / 2 in integer arithmetic
    let expected_quorum = (params.validator_count + expected_f + 1).div_ceil(2);

    params.max_byzantine == expected_f
        && params.quorum_threshold == expected_quorum
        && params.commit_threshold == expected_quorum
        && params.dilithium_security_level == 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiqbft_types::config::SafetyParams;

    #[test]
    fn test_no_two_blocks_finalized_at_same_height() {
        let params = SafetyParams::from_validator_count(4);
        let mut checker = SafetyChecker::new(params).unwrap();

        let hash_a = [0xAA; 32];
        let hash_b = [0xBB; 32];

        // First finalization at height 1 succeeds.
        assert!(checker.record_finalization(1, hash_a).is_ok());

        // Same block at height 1 is fine (idempotent).
        assert!(checker.record_finalization(1, hash_a).is_ok());

        // Different block at height 1 is a safety violation.
        let result = checker.record_finalization(1, hash_b);
        assert!(matches!(
            result,
            Err(SafetyViolation::ConflictingFinalization { .. })
        ));

        // Different height is fine.
        assert!(checker.record_finalization(2, hash_b).is_ok());
    }

    #[test]
    fn test_safety_holds_with_f_byzantine_nodes() {
        // For n=4, f=1: quorum=3, any two quorums of 3 from 4 overlap in 2.
        // Since f=1, at least 1 of the 2 overlapping is honest.
        let params = SafetyParams::from_validator_count(4);
        let checker = SafetyChecker::new(params).unwrap();
        assert!(checker.verify_quorum_intersection());

        // For n=7, f=2: quorum=5, any two quorums of 5 from 7 overlap in 3.
        // Since f=2, at least 1 of the 3 overlapping is honest.
        let params = SafetyParams::from_validator_count(7);
        let checker = SafetyChecker::new(params).unwrap();
        assert!(checker.verify_quorum_intersection());
    }

    #[test]
    fn test_ai_compromise_cannot_violate_safety() {
        // Verify safety parameter integrity for various sizes.
        for n in 1..=20 {
            let params = SafetyParams::from_validator_count(n);
            assert!(
                verify_safety_parameter_integrity(&params),
                "Safety parameter integrity failed for n={}",
                n
            );
        }
    }

    #[test]
    fn test_quorum_intersection_with_f_failures() {
        // Verify quorum intersection property for realistic validator counts.
        for n in 4..=100 {
            let f = (n - 1) / 3;
            assert!(
                quorum::verify_quorum_intersection(n, f),
                "Quorum intersection failed for n={}, f={}",
                n,
                f
            );
        }

        // Edge cases where intersection fails.
        assert!(!quorum::verify_quorum_intersection(0, 0)); // empty
        assert!(!quorum::verify_quorum_intersection(3, 2)); // f too high
    }

    #[test]
    fn test_certificate_structure_validation() {
        let params = SafetyParams::from_validator_count(4); // quorum=3
        let checker = SafetyChecker::new(params).unwrap();

        let committee: Vec<ValidatorId> = (0..4).map(|i| ValidatorId::from_index(i)).collect();

        // Valid: 3 unique committee members.
        let signers = vec![
            committee[0].clone(),
            committee[1].clone(),
            committee[2].clone(),
        ];
        assert!(checker
            .verify_certificate_structure(1, &signers, &committee)
            .is_ok());

        // Invalid: only 2 signatures (below quorum).
        let signers = vec![committee[0].clone(), committee[1].clone()];
        assert!(matches!(
            checker.verify_certificate_structure(1, &signers, &committee),
            Err(SafetyViolation::InsufficientCommitSignatures { .. })
        ));

        // Invalid: non-committee member.
        let outsider = ValidatorId::from_index(99);
        let signers = vec![committee[0].clone(), committee[1].clone(), outsider.clone()];
        assert!(matches!(
            checker.verify_certificate_structure(1, &signers, &committee),
            Err(SafetyViolation::InvalidSigner { .. })
        ));

        // Invalid: duplicate signer.
        let signers = vec![
            committee[0].clone(),
            committee[0].clone(),
            committee[1].clone(),
        ];
        assert!(matches!(
            checker.verify_certificate_structure(1, &signers, &committee),
            Err(SafetyViolation::DuplicateSignerInCertificate { .. })
        ));
    }
}
