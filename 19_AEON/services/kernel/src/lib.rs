//! AEON Kernel — Deterministic Execution Kernel
//!
//! Microkernel for execution decisions: consumes only verified protocol events,
//! produces deterministic state transitions and execution authorization events.
//! No HTTP, no DB, no async, no randomness. State is event-sourced; replay(events) => identical state.
//!
//! RFC-AEON-0001: Kernel decides IF execution may occur; Execution VM decides HOW.

mod decision_model;
mod execution_authority;
mod kernel_event_handler;
mod kernel_store;
mod state_machine;
mod transition_guards;

pub use decision_model::{Decision, DecisionState as KernelDecisionState};
pub use execution_authority::PolicyApproval;
pub use kernel_event_handler::{apply_event, replay, KernelOutput, KernelOutputEvent};
pub use kernel_store::KernelStore;
pub use state_machine::{State, allowed_transitions, can_transition};
pub use transition_guards::{
    apply_transition, guard_executing_to_executed, guard_executing_to_failed,
    guard_eligible_to_executing, guard_proposed_to_validated, guard_validated_to_eligible,
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum KernelError {
    #[error("unverified input rejected")]
    UnverifiedInput,
    #[error("invalid transition from {0:?} to {1:?}")]
    InvalidTransition(State, State),
    #[error("guard check failed")]
    GuardFailed,
    #[error("event type not accepted by kernel")]
    RejectedEventType,
    #[error("nonce out of order: expected {expected}, got {got}")]
    NonceOutOfOrder { expected: u64, got: u64 },
    #[error("decision not found")]
    DecisionNotFound,
}
