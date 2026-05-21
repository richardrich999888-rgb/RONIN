//! AEON Kernel — State machine specification
//!
//! Lifecycle states and allowed transitions. All transitions are guarded;
//! no skips. Pure deterministic logic; no I/O.
//!
//! Allowed transitions:
//!   PROPOSED → VALIDATED
//!   VALIDATED → ELIGIBLE
//!   ELIGIBLE → EXECUTING
//!   EXECUTING → EXECUTED | FAILED
//!
//! REPLAY: Applying the same event sequence always yields the same state.
//! State is derived only from events; no system time or external input.

use crate::decision_model::DecisionState as DState;

/// Kernel lifecycle states. Must match RFC-AEON-0001 and event schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Proposed,
    Validated,
    Eligible,
    Executing,
    Executed,
    Failed,
}

impl From<DState> for State {
    fn from(d: DState) -> Self {
        match d {
            DState::Proposed => State::Proposed,
            DState::Validated => State::Validated,
            DState::Eligible => State::Eligible,
            DState::Executing => State::Executing,
            DState::Executed => State::Executed,
            DState::Failed => State::Failed,
        }
    }
}

/// Returns the only allowed next state(s) for a given current state.
/// Used by transition_guards to validate before applying.
pub fn allowed_transitions(from: State) -> &'static [State] {
    match from {
        State::Proposed => &[State::Validated],
        State::Validated => &[State::Eligible],
        State::Eligible => &[State::Executing],
        State::Executing => &[State::Executed, State::Failed],
        State::Executed | State::Failed => &[],
    }
}

/// Returns true iff transition from -> to is allowed.
pub fn can_transition(from: State, to: State) -> bool {
    allowed_transitions(from).contains(&to)
}

/// Maps State to DecisionState for persistence.
pub fn to_decision_state(s: State) -> DState {
    match s {
        State::Proposed => DState::Proposed,
        State::Validated => DState::Validated,
        State::Eligible => DState::Eligible,
        State::Executing => DState::Executing,
        State::Executed => DState::Executed,
        State::Failed => DState::Failed,
    }
}
