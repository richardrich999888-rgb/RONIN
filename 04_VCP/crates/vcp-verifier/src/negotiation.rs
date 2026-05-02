//! Verification level negotiation.
//!
//! Determines the verification level to use based on requester needs,
//! provider capabilities, and governance mandates.

use crate::errors::VerifierError;
use vcp_types::verification_level::VerificationLevel;

/// Negotiate the verification level between requester and provider.
///
/// Rules:
/// 1. If governance mandates a level, the result is at least that level.
/// 2. The provider cannot exceed their maximum capability.
/// 3. The requester gets at least their minimum requirement.
/// 4. If these constraints are unsatisfiable, negotiation fails.
///
/// The negotiated level is: `max(requester_min, governance_mandate) ≤ result ≤ provider_max`
pub fn negotiate_level(
    requester_min: VerificationLevel,
    provider_max: VerificationLevel,
    governance_mandate: Option<VerificationLevel>,
) -> Result<VerificationLevel, VerifierError> {
    // The effective minimum is the max of requester's demand and governance mandate
    let effective_min = match governance_mandate {
        Some(mandate) => std::cmp::max(requester_min, mandate),
        None => requester_min,
    };

    // If effective minimum exceeds provider capability, negotiation fails
    if effective_min > provider_max {
        return Err(VerifierError::NegotiationFailed {
            effective_min,
            provider_max,
        });
    }

    // The negotiated level is the effective minimum
    // (provider can do more, but we only need the minimum that satisfies all parties)
    Ok(effective_min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requester_l3_provider_l5() {
        let result = negotiate_level(
            VerificationLevel::DVPVerified,
            VerificationLevel::FormallyProven,
            None,
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::DVPVerified);
    }

    #[test]
    fn requester_l4_provider_l2_fails() {
        let result = negotiate_level(
            VerificationLevel::TEEAttested,
            VerificationLevel::CheckpointVerified,
            None,
        );
        assert!(matches!(result, Err(VerifierError::NegotiationFailed { .. })));
    }

    #[test]
    fn governance_mandates_l3_requester_wants_l1() {
        let result = negotiate_level(
            VerificationLevel::CommitmentBound,
            VerificationLevel::FormallyProven,
            Some(VerificationLevel::DVPVerified),
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::DVPVerified);
    }

    #[test]
    fn governance_mandates_l3_provider_supports_l2_fails() {
        let result = negotiate_level(
            VerificationLevel::SelfReported,
            VerificationLevel::CheckpointVerified,
            Some(VerificationLevel::DVPVerified),
        );
        assert!(matches!(result, Err(VerifierError::NegotiationFailed { .. })));
    }

    #[test]
    fn equal_levels() {
        let result = negotiate_level(
            VerificationLevel::CheckpointVerified,
            VerificationLevel::CheckpointVerified,
            None,
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::CheckpointVerified);
    }

    #[test]
    fn l0_requester_l0_provider() {
        let result = negotiate_level(
            VerificationLevel::SelfReported,
            VerificationLevel::SelfReported,
            None,
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::SelfReported);
    }

    #[test]
    fn governance_below_requester() {
        let result = negotiate_level(
            VerificationLevel::TEEAttested,
            VerificationLevel::FormallyProven,
            Some(VerificationLevel::CheckpointVerified),
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::TEEAttested);
    }

    #[test]
    fn l5_all_around() {
        let result = negotiate_level(
            VerificationLevel::FormallyProven,
            VerificationLevel::FormallyProven,
            Some(VerificationLevel::FormallyProven),
        )
        .unwrap();
        assert_eq!(result, VerificationLevel::FormallyProven);
    }
}
