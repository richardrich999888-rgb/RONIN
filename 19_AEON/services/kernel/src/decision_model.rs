//! AEON Kernel — Decision object model
//!
//! Deterministic structure for a single execution decision. All fields are immutable
//! except `current_state`. State is the only mutable dimension; transitions are
//! applied via the state machine. No I/O, no randomness.
//!
//! RFC-AEON-0001: Decision object; event-sourced.

use serde::{Deserialize, Serialize};

use crate::state_machine::State;

/// Decision lifecycle state (kernel internal; maps to protocol STATE_CHANGED).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionState {
    Proposed,
    Validated,
    Eligible,
    Executing,
    Executed,
    Failed,
}

impl From<State> for DecisionState {
    fn from(s: State) -> Self {
        match s {
            State::Proposed => DecisionState::Proposed,
            State::Validated => DecisionState::Validated,
            State::Eligible => DecisionState::Eligible,
            State::Executing => DecisionState::Executing,
            State::Executed => DecisionState::Executed,
            State::Failed => DecisionState::Failed,
        }
    }
}

/// Immutable decision identity and parameters. Only `current_state` changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub decision_id: String,
    pub origin_did: String,
    pub confidence_score: f64,
    pub threshold: f64,
    pub policy_ref: String,
    pub expiry_time: u64,
    pub nonce: u64,
    /// Only mutable field; all transitions go through state machine.
    pub current_state: DecisionState,
}

impl Decision {
    /// Build a new decision in PROPOSED state. Used when first applying SIGNAL_VERIFIED.
    /// REPLAY: Same (decision_id, payload) always yields same initial Decision.
    pub fn new_proposed(
        decision_id: String,
        origin_did: String,
        confidence_score: f64,
        threshold: f64,
        policy_ref: String,
        expiry_time: u64,
        nonce: u64,
    ) -> Self {
        Self {
            decision_id,
            origin_did,
            confidence_score,
            threshold,
            policy_ref,
            expiry_time,
            nonce,
            current_state: DecisionState::Proposed,
        }
    }

    pub fn state(&self) -> State {
        match self.current_state {
            DecisionState::Proposed => State::Proposed,
            DecisionState::Validated => State::Validated,
            DecisionState::Eligible => State::Eligible,
            DecisionState::Executing => State::Executing,
            DecisionState::Executed => State::Executed,
            DecisionState::Failed => State::Failed,
        }
    }
}
