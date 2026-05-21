//! Cascade algebra operations.
//!
//! Implements the three formal CVA operations on verification levels:
//! compose (min), conjoin (max), and weaken (downgrade).
//!
//! ## Algebraic Properties
//!
//! - Compose is associative and commutative.
//! - Compose has identity element L5 (FormallyProven).
//! - Conjoin is associative and commutative.
//! - Conjoin has identity element L0 (SelfReported).
//! - Weaken is monotone: `weaken(L, L') = L'` only if `L' <= L`.

use vcp_types::errors::VCPError;
use vcp_types::verification_level::VerificationLevel;

/// Composes two verification levels via sequential delegation.
///
/// Returns `min(l1, l2)` — the weakest-link in the delegation chain.
/// Trust cannot be amplified through delegation.
///
/// # Examples
///
/// ```text
/// compose(L4, L2) = L2  // TEEAttested delegating to CheckpointVerified
/// compose(L5, L5) = L5  // Both formally proven
/// compose(L0, L5) = L0  // Self-reported breaks the chain
/// ```
pub fn compose(l1: VerificationLevel, l2: VerificationLevel) -> VerificationLevel {
    std::cmp::min(l1, l2)
}

/// Composes a chain of verification levels.
///
/// Returns `min(levels)` — the weakest link across all hops.
///
/// # Errors
///
/// Returns `VCPError::EmptyInput` if the slice is empty.
pub fn compose_chain(levels: &[VerificationLevel]) -> Result<VerificationLevel, VCPError> {
    levels
        .iter()
        .copied()
        .min()
        .ok_or(VCPError::EmptyInput {
            operation: "cascade_compose_chain",
        })
}

/// Conjoins two verification levels via parallel independent verification.
///
/// Returns `max(l1, l2)` — independent verification strengthens trust.
/// Only valid when both proofs verify the **same** delegation.
pub fn conjoin(l1: VerificationLevel, l2: VerificationLevel) -> VerificationLevel {
    std::cmp::max(l1, l2)
}

/// Conjoins multiple independent verification levels.
///
/// Returns `max(levels)` — strongest independent verification wins.
///
/// # Errors
///
/// Returns `VCPError::EmptyInput` if the slice is empty.
pub fn conjoin_parallel(levels: &[VerificationLevel]) -> Result<VerificationLevel, VCPError> {
    levels
        .iter()
        .copied()
        .max()
        .ok_or(VCPError::EmptyInput {
            operation: "cascade_conjoin_parallel",
        })
}

/// Weakens (downgrades) a verification level to a lower target.
///
/// A higher-level proof always satisfies a lower-level requirement.
///
/// # Errors
///
/// Returns `VCPError::CannotWeaken` if `target > current`.
pub fn weaken(
    current: VerificationLevel,
    target: VerificationLevel,
) -> Result<VerificationLevel, VCPError> {
    if target > current {
        return Err(VCPError::CannotWeaken);
    }
    Ok(target)
}

/// Computes the effective verification level for a negotiation.
///
/// `effective_level = max(requester_min, governance_mandate)`.
/// Capped at `provider_max`. Returns `None` if the effective level
/// exceeds what the provider can offer.
pub fn negotiate_level(
    requester_min: VerificationLevel,
    governance_mandate: VerificationLevel,
    provider_max: VerificationLevel,
) -> Option<VerificationLevel> {
    let effective = std::cmp::max(requester_min, governance_mandate);
    if effective > provider_max {
        None
    } else {
        Some(effective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vcp_types::verification_level::VerificationLevel::*;

    #[test]
    fn compose_takes_minimum() {
        assert_eq!(compose(TEEAttested, CheckpointVerified), CheckpointVerified);
        assert_eq!(compose(FormallyProven, SelfReported), SelfReported);
        assert_eq!(compose(DVPVerified, DVPVerified), DVPVerified);
    }

    #[test]
    fn compose_is_commutative() {
        for a in 0..=5u8 {
            for b in 0..=5u8 {
                let la = VerificationLevel::from_u8(a).unwrap();
                let lb = VerificationLevel::from_u8(b).unwrap();
                assert_eq!(compose(la, lb), compose(lb, la));
            }
        }
    }

    #[test]
    fn compose_is_associative() {
        let levels = [SelfReported, CommitmentBound, CheckpointVerified,
                      DVPVerified, TEEAttested, FormallyProven];
        for &a in &levels {
            for &b in &levels {
                for &c in &levels {
                    assert_eq!(
                        compose(compose(a, b), c),
                        compose(a, compose(b, c)),
                        "associativity failed for {:?}, {:?}, {:?}", a, b, c
                    );
                }
            }
        }
    }

    #[test]
    fn compose_identity_is_l5() {
        for code in 0..=5u8 {
            let l = VerificationLevel::from_u8(code).unwrap();
            assert_eq!(compose(l, FormallyProven), l);
            assert_eq!(compose(FormallyProven, l), l);
        }
    }

    #[test]
    fn compose_chain_works() {
        let chain = vec![TEEAttested, FormallyProven, CheckpointVerified, DVPVerified];
        assert_eq!(compose_chain(&chain).unwrap(), CheckpointVerified);
    }

    #[test]
    fn compose_chain_single() {
        assert_eq!(compose_chain(&[DVPVerified]).unwrap(), DVPVerified);
    }

    #[test]
    fn compose_chain_empty_fails() {
        assert!(compose_chain(&[]).is_err());
    }

    #[test]
    fn conjoin_takes_maximum() {
        assert_eq!(conjoin(CommitmentBound, DVPVerified), DVPVerified);
        assert_eq!(conjoin(SelfReported, FormallyProven), FormallyProven);
        assert_eq!(conjoin(TEEAttested, TEEAttested), TEEAttested);
    }

    #[test]
    fn conjoin_is_commutative() {
        for a in 0..=5u8 {
            for b in 0..=5u8 {
                let la = VerificationLevel::from_u8(a).unwrap();
                let lb = VerificationLevel::from_u8(b).unwrap();
                assert_eq!(conjoin(la, lb), conjoin(lb, la));
            }
        }
    }

    #[test]
    fn conjoin_is_associative() {
        let levels = [SelfReported, CommitmentBound, CheckpointVerified,
                      DVPVerified, TEEAttested, FormallyProven];
        for &a in &levels {
            for &b in &levels {
                for &c in &levels {
                    assert_eq!(
                        conjoin(conjoin(a, b), c),
                        conjoin(a, conjoin(b, c)),
                    );
                }
            }
        }
    }

    #[test]
    fn conjoin_identity_is_l0() {
        for code in 0..=5u8 {
            let l = VerificationLevel::from_u8(code).unwrap();
            assert_eq!(conjoin(l, SelfReported), l);
            assert_eq!(conjoin(SelfReported, l), l);
        }
    }

    #[test]
    fn conjoin_parallel_works() {
        let par = vec![CommitmentBound, DVPVerified, CheckpointVerified];
        assert_eq!(conjoin_parallel(&par).unwrap(), DVPVerified);
    }

    #[test]
    fn conjoin_parallel_empty_fails() {
        assert!(conjoin_parallel(&[]).is_err());
    }

    #[test]
    fn weaken_downgrade_succeeds() {
        let result = weaken(TEEAttested, CommitmentBound).unwrap();
        assert_eq!(result, CommitmentBound);
    }

    #[test]
    fn weaken_same_level_succeeds() {
        let result = weaken(DVPVerified, DVPVerified).unwrap();
        assert_eq!(result, DVPVerified);
    }

    #[test]
    fn weaken_upgrade_fails() {
        let result = weaken(CheckpointVerified, TEEAttested);
        assert!(result.is_err());
    }

    #[test]
    fn weaken_to_l0_always_succeeds() {
        for code in 0..=5u8 {
            let l = VerificationLevel::from_u8(code).unwrap();
            assert_eq!(weaken(l, SelfReported).unwrap(), SelfReported);
        }
    }

    #[test]
    fn negotiate_level_basic() {
        // requester wants L2, governance requires L1, provider can do L4
        let result = negotiate_level(CheckpointVerified, CommitmentBound, TEEAttested);
        assert_eq!(result, Some(CheckpointVerified));
    }

    #[test]
    fn negotiate_level_governance_wins() {
        // requester wants L1, governance requires L3, provider can do L5
        let result = negotiate_level(CommitmentBound, DVPVerified, FormallyProven);
        assert_eq!(result, Some(DVPVerified));
    }

    #[test]
    fn negotiate_level_exceeds_provider() {
        // effective = max(L4, L3) = L4, but provider can only do L2
        let result = negotiate_level(TEEAttested, DVPVerified, CheckpointVerified);
        assert_eq!(result, None);
    }

    #[test]
    fn negotiate_level_exact_match() {
        let result = negotiate_level(DVPVerified, DVPVerified, DVPVerified);
        assert_eq!(result, Some(DVPVerified));
    }

    #[test]
    fn compose_conjoin_distributive_property() {
        // compose distributes over conjoin:
        // compose(a, conjoin(b, c)) = conjoin(compose(a, b), compose(a, c))
        // i.e., min(a, max(b, c)) = max(min(a, b), min(a, c))
        let levels = [SelfReported, CommitmentBound, CheckpointVerified,
                      DVPVerified, TEEAttested, FormallyProven];
        for &a in &levels {
            for &b in &levels {
                for &c in &levels {
                    assert_eq!(
                        compose(a, conjoin(b, c)),
                        conjoin(compose(a, b), compose(a, c)),
                        "distributivity failed for {:?}, {:?}, {:?}", a, b, c
                    );
                }
            }
        }
    }
}
