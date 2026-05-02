//! Byzantine behavior simulator for AI-QBFT integration testing.
//!
//! Provides configurable Byzantine behaviors that can be injected into
//! simulated validators. Each behavior corresponds to a real-world attack
//! vector that the consensus protocol must tolerate (up to f Byzantine nodes).
//!
//! ## Supported Behaviors
//!
//! - `Honest` — Follow the protocol exactly.
//! - `Silent` — Never send any messages (crash fault).
//! - `Equivocating` — Send conflicting messages to different validators.
//! - `InvalidVAIC` — Produce intentionally invalid VAIC certificates.
//! - `WrongLeader` — Propose blocks when not the elected leader.
//! - `StaleMessages` — Send messages with old height/view.
//! - `ForgedSignature` — Send messages with invalid Dilithium-3 signatures.

use aiqbft_types::validator::ValidatorId;

/// Configurable Byzantine behavior for a simulated validator.
#[derive(Clone, Debug, PartialEq)]
pub enum ByzantineBehavior {
    /// Follow the protocol exactly.
    Honest,
    /// Stop sending messages (simulates crash).
    Silent,
    /// Send conflicting PRE_PREPAREs to different validators.
    Equivocating,
    /// Produce VAIC certificates with tampered entropy or wrong leader.
    InvalidVAIC,
    /// Attempt to propose blocks when not the elected leader.
    WrongLeader,
    /// Send messages referencing stale heights or views.
    StaleMessages,
    /// Send messages with invalid Dilithium-3 signatures (PQC forgery attempt).
    ForgedSignature,
}

/// Configuration for a simulated Byzantine validator.
#[derive(Clone, Debug)]
pub struct ByzantineValidator {
    /// The validator's identity.
    pub id: ValidatorId,
    /// The Byzantine behavior this validator exhibits.
    pub behavior: ByzantineBehavior,
    /// After which tick the behavior activates (0 = from start).
    pub activate_at_tick: u64,
}

impl ByzantineValidator {
    /// Create a new Byzantine validator configuration.
    ///
    /// # Arguments
    ///
    /// * `id` - The validator identity.
    /// * `behavior` - Which Byzantine behavior to exhibit.
    pub fn new(id: ValidatorId, behavior: ByzantineBehavior) -> Self {
        Self {
            id,
            behavior,
            activate_at_tick: 0,
        }
    }

    /// Create a Byzantine validator that activates after a delay.
    ///
    /// # Arguments
    ///
    /// * `id` - The validator identity.
    /// * `behavior` - Which Byzantine behavior to exhibit.
    /// * `activate_at_tick` - Tick at which behavior activates.
    pub fn delayed(id: ValidatorId, behavior: ByzantineBehavior, activate_at_tick: u64) -> Self {
        Self {
            id,
            behavior,
            activate_at_tick,
        }
    }

    /// Check if the Byzantine behavior is active at the given tick.
    pub fn is_active(&self, current_tick: u64) -> bool {
        current_tick >= self.activate_at_tick
    }

    /// Check if this validator should suppress messages at the given tick.
    pub fn should_suppress(&self, current_tick: u64) -> bool {
        self.is_active(current_tick) && self.behavior == ByzantineBehavior::Silent
    }

    /// Check if this validator should forge signatures at the given tick.
    pub fn should_forge_signature(&self, current_tick: u64) -> bool {
        self.is_active(current_tick) && self.behavior == ByzantineBehavior::ForgedSignature
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_honest_never_suppresses() {
        let v = ByzantineValidator::new(ValidatorId::from_index(0), ByzantineBehavior::Honest);
        assert!(!v.should_suppress(0));
        assert!(!v.should_suppress(1000));
    }

    #[test]
    fn test_silent_suppresses_after_activation() {
        let v =
            ByzantineValidator::delayed(ValidatorId::from_index(1), ByzantineBehavior::Silent, 10);
        assert!(!v.should_suppress(5));
        assert!(v.should_suppress(10));
        assert!(v.should_suppress(100));
    }

    #[test]
    fn test_forged_signature_behavior() {
        let v = ByzantineValidator::new(
            ValidatorId::from_index(2),
            ByzantineBehavior::ForgedSignature,
        );
        assert!(v.should_forge_signature(0));
        assert!(!v.should_suppress(0));
    }
}
