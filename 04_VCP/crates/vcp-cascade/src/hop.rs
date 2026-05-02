//! Delegation hop types for cascaded verification chains.
//!
//! A `DelegationHop` represents a single step in a multi-agent delegation
//! chain, recording who delegated to whom, the verification level achieved,
//! and the entropy consumed during the delegated computation.
//!
//! ## Invariants
//!
//! - A hop's delegator and delegatee must be different agents.
//! - Each hop is signed by the delegator (signature verified externally).
//! - Entropy consumed must be non-zero (some computation must occur).

use vcp_types::errors::VCPError;
use vcp_types::identifiers::AgentId;
use vcp_types::verification_level::VerificationLevel;

/// A single delegation hop in a cascade chain.
///
/// Records a verified delegation from `delegator` to `delegatee` at
/// a specific verification level. The `proof_reference` points to the
/// actual verification proof for this hop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationHop {
    /// The agent that delegated work.
    delegator: AgentId,
    /// The agent that performed the delegated work.
    delegatee: AgentId,
    /// The verification level achieved for this hop.
    verification_level: VerificationLevel,
    /// SHA-256 reference to the full verification proof.
    proof_reference: [u8; 32],
    /// Entropy consumed during the delegated computation.
    entropy_consumed: u64,
}

impl DelegationHop {
    /// Creates a new delegation hop.
    ///
    /// # Arguments
    ///
    /// * `delegator` — The agent delegating work.
    /// * `delegatee` — The agent performing work.
    /// * `verification_level` — The achieved verification level.
    /// * `proof_reference` — SHA-256 hash of the hop's proof.
    /// * `entropy_consumed` — Entropy consumed (must be > 0).
    ///
    /// # Errors
    ///
    /// - `VCPError::CanonicalOverflow` if delegator == delegatee.
    /// - `VCPError::InsufficientEntropy` if entropy_consumed == 0.
    pub fn new(
        delegator: AgentId,
        delegatee: AgentId,
        verification_level: VerificationLevel,
        proof_reference: [u8; 32],
        entropy_consumed: u64,
    ) -> Result<Self, VCPError> {
        if delegator == delegatee {
            return Err(VCPError::CanonicalOverflow {
                description: "delegation hop: delegator == delegatee (self-delegation)".to_string(),
            });
        }
        if entropy_consumed == 0 {
            return Err(VCPError::InsufficientEntropy {
                step: 0,
                actual: 0,
                minimum: 1,
            });
        }

        Ok(Self {
            delegator,
            delegatee,
            verification_level,
            proof_reference,
            entropy_consumed,
        })
    }

    /// Returns the delegating agent.
    pub fn delegator(&self) -> &AgentId {
        &self.delegator
    }

    /// Returns the delegatee agent.
    pub fn delegatee(&self) -> &AgentId {
        &self.delegatee
    }

    /// Returns the verification level for this hop.
    pub fn verification_level(&self) -> VerificationLevel {
        self.verification_level
    }

    /// Returns the proof reference hash.
    pub fn proof_reference(&self) -> &[u8; 32] {
        &self.proof_reference
    }

    /// Returns the entropy consumed during this hop.
    pub fn entropy_consumed(&self) -> u64 {
        self.entropy_consumed
    }
}

impl core::fmt::Display for DelegationHop {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{:?} --[{}]--> {:?} (entropy={})",
            self.delegator,
            self.verification_level.label(),
            self.delegatee,
            self.entropy_consumed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent(n: u8) -> AgentId {
        let mut bytes = [0u8; 32];
        bytes[0] = n;
        bytes[31] = 1;
        AgentId::new(bytes).unwrap()
    }

    #[test]
    fn hop_creation_valid() {
        let hop = DelegationHop::new(
            make_agent(1),
            make_agent(2),
            VerificationLevel::CheckpointVerified,
            [0xAA; 32],
            100,
        )
        .unwrap();
        assert_eq!(hop.delegator(), &make_agent(1));
        assert_eq!(hop.delegatee(), &make_agent(2));
        assert_eq!(hop.verification_level(), VerificationLevel::CheckpointVerified);
        assert_eq!(hop.entropy_consumed(), 100);
    }

    #[test]
    fn hop_rejects_self_delegation() {
        let agent = make_agent(1);
        let result = DelegationHop::new(
            agent,
            agent,
            VerificationLevel::SelfReported,
            [0; 32],
            100,
        );
        assert!(result.is_err());
    }

    #[test]
    fn hop_rejects_zero_entropy() {
        let result = DelegationHop::new(
            make_agent(1),
            make_agent(2),
            VerificationLevel::CommitmentBound,
            [0xBB; 32],
            0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn hop_equality() {
        let h1 = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::DVPVerified, [0xCC; 32], 50,
        ).unwrap();
        let h2 = h1.clone();
        assert_eq!(h1, h2);
    }

    #[test]
    fn hop_different_level_not_equal() {
        let h1 = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::DVPVerified, [0xCC; 32], 50,
        ).unwrap();
        let h2 = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::TEEAttested, [0xCC; 32], 50,
        ).unwrap();
        assert_ne!(h1, h2);
    }

    #[test]
    fn hop_display() {
        let hop = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::TEEAttested, [0; 32], 42,
        ).unwrap();
        let s = format!("{hop}");
        assert!(s.contains("TEEAttested"));
        assert!(s.contains("42"));
    }

    #[test]
    fn hop_min_entropy() {
        let hop = DelegationHop::new(
            make_agent(1), make_agent(2),
            VerificationLevel::SelfReported, [0xFF; 32], 1,
        ).unwrap();
        assert_eq!(hop.entropy_consumed(), 1);
    }
}
