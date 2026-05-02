//! Verification levels for the VCP protocol.
//!
//! Defines the discrete trust levels of the VCP verification hierarchy.
//! Levels form a total order (L0 < L1 < L2 < L3 < L4 < L5) used in
//! cascade algebra (compose = min, conjoin = max).
//!
//! ## Physical Invariant
//!
//! Higher levels correspond to stronger verification guarantees with
//! higher computational cost. The ordering is monotonic with respect
//! to both trust and resource expenditure.

use crate::errors::VCPError;
use core::fmt;

/// Discrete verification levels in the VCP trust hierarchy.
///
/// Each level subsumes all guarantees of lower levels:
/// - **L0 (SelfReported)**: No verification — agent's claim only.
/// - **L1 (CommitmentBound)**: Cryptographic commitments bind inputs/outputs.
/// - **L2 (CheckpointVerified)**: Execution trace with verifiable checkpoints.
/// - **L3 (DVPVerified)**: Differential verification via re-execution sampling.
/// - **L4 (TEEAttested)**: Hardware-attested execution in a Trusted Execution Environment.
/// - **L5 (FormallyProven)**: Zero-knowledge proof of correct execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum VerificationLevel {
    /// No verification beyond the agent's self-report.
    SelfReported = 0,
    /// Cryptographic commitment binding (Section 5).
    CommitmentBound = 1,
    /// Checkpoint-verified execution (Section 8).
    CheckpointVerified = 2,
    /// Differential verification via re-execution (Section 17).
    DVPVerified = 3,
    /// TEE hardware attestation (Section 6).
    TEEAttested = 4,
    /// Formally proven via ZK proof (Section 10).
    FormallyProven = 5,
}

impl VerificationLevel {
    /// Returns the numeric code for wire serialization.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Creates a level from its numeric code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not in [0, 5].
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0 => Ok(Self::SelfReported),
            1 => Ok(Self::CommitmentBound),
            2 => Ok(Self::CheckpointVerified),
            3 => Ok(Self::DVPVerified),
            4 => Ok(Self::TEEAttested),
            5 => Ok(Self::FormallyProven),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "verification_level",
                value: code.to_string(),
                min: "0".to_string(),
                max: "5".to_string(),
            }),
        }
    }

    /// Returns the base trust score for this level (0.0 to 1.0).
    ///
    /// These are the canonical trust scores used in temporal decay
    /// and cascade algebra computations.
    pub fn base_trust(self) -> f64 {
        match self {
            Self::SelfReported => 0.0,
            Self::CommitmentBound => 0.3,
            Self::CheckpointVerified => 0.6,
            Self::DVPVerified => 0.75,
            Self::TEEAttested => 0.9,
            Self::FormallyProven => 0.99,
        }
    }

    /// Returns a human-readable label for display purposes.
    pub fn label(self) -> &'static str {
        match self {
            Self::SelfReported => "L0:SelfReported",
            Self::CommitmentBound => "L1:CommitmentBound",
            Self::CheckpointVerified => "L2:CheckpointVerified",
            Self::DVPVerified => "L3:DVPVerified",
            Self::TEEAttested => "L4:TEEAttested",
            Self::FormallyProven => "L5:FormallyProven",
        }
    }

    /// Returns the minimum verification level (L0).
    pub fn minimum() -> Self {
        Self::SelfReported
    }

    /// Returns the maximum verification level (L5).
    pub fn maximum() -> Self {
        Self::FormallyProven
    }
}

impl fmt::Display for VerificationLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_ordering_is_total_and_correct() {
        use VerificationLevel::*;
        assert!(SelfReported < CommitmentBound);
        assert!(CommitmentBound < CheckpointVerified);
        assert!(CheckpointVerified < DVPVerified);
        assert!(DVPVerified < TEEAttested);
        assert!(TEEAttested < FormallyProven);
    }

    #[test]
    fn level_equality() {
        assert_eq!(VerificationLevel::DVPVerified, VerificationLevel::DVPVerified);
        assert_ne!(VerificationLevel::DVPVerified, VerificationLevel::TEEAttested);
    }

    #[test]
    fn roundtrip_u8() {
        for code in 0..=5u8 {
            let level = VerificationLevel::from_u8(code).unwrap();
            assert_eq!(level.as_u8(), code);
        }
    }

    #[test]
    fn from_u8_rejects_invalid() {
        assert!(VerificationLevel::from_u8(6).is_err());
        assert!(VerificationLevel::from_u8(255).is_err());
    }

    #[test]
    fn base_trust_monotonically_increasing() {
        let levels = [
            VerificationLevel::SelfReported,
            VerificationLevel::CommitmentBound,
            VerificationLevel::CheckpointVerified,
            VerificationLevel::DVPVerified,
            VerificationLevel::TEEAttested,
            VerificationLevel::FormallyProven,
        ];
        for window in levels.windows(2) {
            assert!(
                window[0].base_trust() < window[1].base_trust(),
                "{} base trust ({}) should be less than {} base trust ({})",
                window[0].label(),
                window[0].base_trust(),
                window[1].label(),
                window[1].base_trust(),
            );
        }
    }

    #[test]
    fn base_trust_in_unit_interval() {
        for code in 0..=5u8 {
            let level = VerificationLevel::from_u8(code).unwrap();
            let trust = level.base_trust();
            assert!((0.0..=1.0).contains(&trust), "trust {trust} out of [0,1]");
        }
    }

    #[test]
    fn min_and_max() {
        assert_eq!(VerificationLevel::minimum(), VerificationLevel::SelfReported);
        assert_eq!(VerificationLevel::maximum(), VerificationLevel::FormallyProven);
        assert!(VerificationLevel::minimum() < VerificationLevel::maximum());
    }

    #[test]
    fn display_format() {
        assert_eq!(format!("{}", VerificationLevel::TEEAttested), "L4:TEEAttested");
    }

    #[test]
    fn min_max_operations() {
        use VerificationLevel::*;
        // compose = min (cascade algebra)
        assert_eq!(std::cmp::min(TEEAttested, CheckpointVerified), CheckpointVerified);
        // conjoin = max
        assert_eq!(std::cmp::max(CommitmentBound, DVPVerified), DVPVerified);
    }

    #[test]
    fn hash_consistency() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(VerificationLevel::DVPVerified);
        assert!(set.contains(&VerificationLevel::DVPVerified));
        assert!(!set.contains(&VerificationLevel::TEEAttested));
    }
}
