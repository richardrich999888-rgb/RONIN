//! AEON Kernel — Transition guard checks
//!
//! Every transition is gated by deterministic guards. No I/O, no randomness.
//! Guards are pure functions of decision + (optional) policy approval flag.
//!
//! REPLAY: Same (decision, policy_approved) => same guard result.

use crate::decision_model::Decision;
use crate::execution_authority::PolicyApproval;
use crate::state_machine::{can_transition, State, to_decision_state};
use crate::KernelError;

/// Guard: PROPOSED → VALIDATED. Requires verification_flag from verified event.
pub fn guard_proposed_to_validated(decision: &Decision, verification_flag: bool) -> Result<(), KernelError> {
    if decision.current_state != crate::decision_model::DecisionState::Proposed {
        return Err(KernelError::InvalidTransition(
            decision.current_state.into(),
            State::Validated,
        ));
    }
    if !verification_flag {
        return Err(KernelError::UnverifiedInput);
    }
    Ok(())
}

/// Guard: VALIDATED → ELIGIBLE. Requires threshold and policy approval (abstract).
/// Policy approval is provided by external policy engine via PolicyApproval trait.
pub fn guard_validated_to_eligible<P: PolicyApproval>(
    decision: &Decision,
    policy: &P,
) -> Result<(), KernelError> {
    if decision.current_state != crate::decision_model::DecisionState::Validated {
        return Err(KernelError::InvalidTransition(
            decision.current_state.into(),
            State::Eligible,
        ));
    }
    if decision.confidence_score < decision.threshold {
        return Err(KernelError::GuardFailed);
    }
    if !policy.is_approved(decision) {
        return Err(KernelError::GuardFailed);
    }
    Ok(())
}

/// Guard: ELIGIBLE → EXECUTING. No extra condition; runtime will consume EXECUTE_ACTION.
pub fn guard_eligible_to_executing(decision: &Decision) -> Result<(), KernelError> {
    if decision.current_state != crate::decision_model::DecisionState::Eligible {
        return Err(KernelError::InvalidTransition(
            decision.current_state.into(),
            State::Executing,
        ));
    }
    Ok(())
}

/// Guard: EXECUTING → EXECUTED.
pub fn guard_executing_to_executed(decision: &Decision) -> Result<(), KernelError> {
    if decision.current_state != crate::decision_model::DecisionState::Executing {
        return Err(KernelError::InvalidTransition(
            decision.current_state.into(),
            State::Executed,
        ));
    }
    Ok(())
}

/// Guard: EXECUTING → FAILED.
pub fn guard_executing_to_failed(decision: &Decision) -> Result<(), KernelError> {
    if decision.current_state != crate::decision_model::DecisionState::Executing {
        return Err(KernelError::InvalidTransition(
            decision.current_state.into(),
            State::Failed,
        ));
    }
    Ok(())
}

/// Apply transition to decision in place. Call only after guard passed.
/// REPLAY: Same transition applied in same order => same final state.
pub fn apply_transition(
    decision: &mut Decision,
    to: State,
) -> Result<(), KernelError> {
    if !can_transition(decision.state(), to) {
        return Err(KernelError::InvalidTransition(decision.state(), to));
    }
    decision.current_state = to_decision_state(to);
    Ok(())
}
