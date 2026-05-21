//! AEON Kernel — Event handler (apply_event)
//!
//! Consumes only verified protocol events; produces deterministic state transitions
//! and execution authorization events. Rejects: wrong event type, nonce out of order,
//! duplicate event_id, missing verification_flag.
//!
//! REPLAY: apply_event is pure w.r.t. (store, event); replay(events) => identical state.

use aeon_events::{
    AeonEvent, AeonEventPayload, DecisionState as WireDecisionState, EventMetadata,
    ExecutionEligiblePayload, StateChangedPayload,
};

use crate::decision_model::{Decision, DecisionState};
use crate::execution_authority::PolicyApproval;
use crate::kernel_store::KernelStore;
use crate::state_machine::State;
use crate::transition_guards::{apply_transition, guard_proposed_to_validated, guard_validated_to_eligible};
use crate::KernelError;

/// Output events emitted by the kernel. Emitted only STATE_CHANGED and EXECUTION_ELIGIBLE.
#[derive(Debug, Clone)]
pub enum KernelOutputEvent {
    StateChanged {
        metadata: EventMetadata,
        payload: StateChangedPayload,
    },
    ExecutionEligible {
        metadata: EventMetadata,
        payload: ExecutionEligiblePayload,
    },
}

/// Result of apply_event: emitted events (possibly empty) or error.
#[derive(Debug)]
pub struct KernelOutput {
    pub events: Vec<KernelOutputEvent>,
}

impl KernelOutput {
    pub fn empty() -> Self {
        Self { events: vec![] }
    }
}

fn wire_state(s: DecisionState) -> WireDecisionState {
    match s {
        DecisionState::Proposed => WireDecisionState::Proposed,
        DecisionState::Validated => WireDecisionState::Validated,
        DecisionState::Eligible => WireDecisionState::Eligible,
        DecisionState::Executing => WireDecisionState::Executing,
        DecisionState::Executed => WireDecisionState::Executed,
        DecisionState::Failed => WireDecisionState::Failed,
    }
}

/// Apply a single protocol event. Kernel accepts only SIGNAL_VERIFIED, TIME_TICK,
/// EXECUTION_CONFIRMED, EXECUTION_FAILED. Rejects others; rejects nonce out of order;
/// rejects duplicate event_id (idempotent no-op returns Ok(empty)).
///
/// REPLAY: Same (store, event) => same KernelOutput. No I/O, no randomness.
pub fn apply_event<P: PolicyApproval>(
    store: &mut KernelStore,
    policy: &P,
    event: &AeonEvent,
) -> Result<KernelOutput, KernelError> {
    // Reject non-kernel-accepted event types at boundary.
    if !aeon_events::kernel_accepted(event) {
        return Err(KernelError::RejectedEventType);
    }

    let event_id = event.metadata.event_id.clone();
    let decision_id = event.metadata.decision_id.clone();
    let nonce = event.metadata.nonce;

    // Idempotency: same event twice => no-op, return empty (state unchanged).
    if store.already_applied(&event_id) {
        return Ok(KernelOutput::empty());
    }

    let expected = store.expected_nonce(&decision_id);
    if decision_id.is_empty() {
        // TIME_TICK: decision_id empty; no decision update. Just mark applied if we track by event_id.
        store.mark_event_applied(event_id);
        return Ok(KernelOutput::empty());
    }
    if nonce != expected {
        return Err(KernelError::NonceOutOfOrder { expected, got: nonce });
    }

    let mut out = KernelOutput::empty();

    match &event.body {
        AeonEventPayload::SignalVerified(p) => {
            let verification_flag = p.verification_flag;
            let decision = match store.get_decision(&decision_id) {
                Some(d) => d.clone(),
                None => Decision::new_proposed(
                    decision_id.clone(),
                    event.metadata.origin_did.clone(),
                    p.confidence_score,
                    0.0, // threshold: policy/guard will gate ELIGIBLE
                    String::new(),
                    event.metadata.timestamp as u64 + 86400_000,
                    nonce,
                ),
            };
            guard_proposed_to_validated(&decision, verification_flag)?;
            let mut d = decision;
            apply_transition(&mut d, State::Validated)?;
            out.events.push(KernelOutputEvent::StateChanged {
                metadata: event.metadata.clone(),
                payload: StateChangedPayload {
                    previous_state: wire_state(DecisionState::Proposed),
                    new_state: wire_state(d.current_state),
                },
            });

            if guard_validated_to_eligible(&d, policy).is_ok() {
                apply_transition(&mut d, State::Eligible)?;
                out.events.push(KernelOutputEvent::ExecutionEligible {
                    metadata: event.metadata.clone(),
                    payload: ExecutionEligiblePayload {
                        contract_id: format!("contract:{}", decision_id),
                        payload_hash: p.payload_hash.clone(),
                    },
                });
            }
            store.update_decision_state(&decision_id, nonce, d);
            store.mark_applied(event_id, &decision_id, nonce);
        }
        AeonEventPayload::ExecutionConfirmed(p) => {
            let mut d = store
                .get_decision(&decision_id)
                .ok_or(KernelError::DecisionNotFound)?
                .clone();
            crate::transition_guards::guard_executing_to_executed(&d)?;
            apply_transition(&mut d, State::Executed)?;
            let _ = p;
            store.update_decision_state(&decision_id, nonce, d);
            store.mark_applied(event_id, &decision_id, nonce);
            out.events.push(KernelOutputEvent::StateChanged {
                metadata: event.metadata.clone(),
                payload: StateChangedPayload {
                    previous_state: wire_state(DecisionState::Executing),
                    new_state: wire_state(DecisionState::Executed),
                },
            });
        }
        AeonEventPayload::ExecutionFailed(p) => {
            let mut d = store
                .get_decision(&decision_id)
                .ok_or(KernelError::DecisionNotFound)?
                .clone();
            crate::transition_guards::guard_executing_to_failed(&d)?;
            apply_transition(&mut d, State::Failed)?;
            let _ = p;
            store.update_decision_state(&decision_id, nonce, d);
            store.mark_applied(event_id, &decision_id, nonce);
            out.events.push(KernelOutputEvent::StateChanged {
                metadata: event.metadata.clone(),
                payload: StateChangedPayload {
                    previous_state: wire_state(DecisionState::Executing),
                    new_state: wire_state(DecisionState::Failed),
                },
            });
        }
        AeonEventPayload::TimeTick(_) => {
            store.mark_event_applied(event_id);
        }
        _ => return Err(KernelError::RejectedEventType),
    }

    Ok(out)
}

/// Replay a sequence of events into an empty store. Resulting state must be identical
/// to applying the same events in order from a fresh store. REPLAY SAFETY: deterministic.
pub fn replay<P: PolicyApproval>(
    policy: &P,
    events: &[AeonEvent],
) -> Result<KernelStore, KernelError> {
    let mut store = KernelStore::new();
    for ev in events {
        apply_event(&mut store, policy, ev)?;
    }
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aeon_events::{EventMetadata, ExecutionConfirmedPayload, SignalVerifiedPayload};
    use aeon_events::{AeonEventPayload, PROTOCOL_VERSION};
    use crate::execution_authority::PolicyApproval;

    fn meta(event_id: &str, decision_id: &str, nonce: u64) -> EventMetadata {
        EventMetadata {
            event_id: event_id.into(),
            decision_id: decision_id.into(),
            nonce,
            timestamp: 1000,
            payload_hash: "h1".into(),
            protocol_version: PROTOCOL_VERSION.into(),
            origin_did: "did:key:z6".into(),
            previous_event_hash: "".into(),
        }
    }

    fn signal_verified_event(event_id: &str, decision_id: &str, nonce: u64) -> AeonEvent {
        AeonEvent {
            metadata: meta(event_id, decision_id, nonce),
            body: AeonEventPayload::SignalVerified(SignalVerifiedPayload {
                payload_hash: "h1".into(),
                confidence_score: 0.9,
                verification_flag: true,
            }),
        }
    }

    struct AlwaysApprove;
    impl PolicyApproval for AlwaysApprove {
        fn is_approved(&self, _: &Decision) -> bool {
            true
        }
    }

    struct NeverApprove;
    impl PolicyApproval for NeverApprove {
        fn is_approved(&self, _: &Decision) -> bool {
            false
        }
    }

    #[test]
    fn valid_transition_sequence_signal_verified_emits_state_changed_and_eligible() {
        let policy = AlwaysApprove;
        let mut store = KernelStore::new();
        let ev = signal_verified_event("e1", "d1", 1);
        let out = apply_event(&mut store, &policy, &ev).unwrap();
        assert_eq!(out.events.len(), 2);
        let d = store.get_decision("d1").unwrap();
        assert_eq!(d.current_state, DecisionState::Eligible);
    }

    #[test]
    fn invalid_transition_rejection_unverified_signal() {
        let policy = AlwaysApprove;
        let mut store = KernelStore::new();
        let ev = AeonEvent {
            metadata: meta("e1", "d1", 1),
            body: AeonEventPayload::SignalVerified(SignalVerifiedPayload {
                payload_hash: "h1".into(),
                confidence_score: 0.9,
                verification_flag: false,
            }),
        };
        let r = apply_event(&mut store, &policy, &ev);
        assert!(r.is_err());
    }

    #[test]
    fn invalid_transition_rejection_nonce_out_of_order() {
        let policy = AlwaysApprove;
        let mut store = KernelStore::new();
        let _ = apply_event(&mut store, &policy, &signal_verified_event("e1", "d1", 1)).unwrap();
        let ev2 = signal_verified_event("e2", "d1", 3); // expected nonce 2
        let r = apply_event(&mut store, &policy, &ev2);
        assert!(matches!(r, Err(KernelError::NonceOutOfOrder { expected: 2, got: 3 })));
    }

    #[test]
    fn duplicate_event_handling_idempotent_no_op() {
        let policy = AlwaysApprove;
        let mut store = KernelStore::new();
        let ev = signal_verified_event("e1", "d1", 1);
        let out1 = apply_event(&mut store, &policy, &ev).unwrap();
        assert_eq!(out1.events.len(), 2);
        let out2 = apply_event(&mut store, &policy, &ev).unwrap();
        assert_eq!(out2.events.len(), 0);
        let d = store.get_decision("d1").unwrap();
        assert_eq!(d.current_state, DecisionState::Eligible);
    }

    #[test]
    fn replay_reconstruction_identical_state() {
        let policy = AlwaysApprove;
        let events = vec![
            signal_verified_event("e1", "d1", 1),
            signal_verified_event("e2", "d2", 1),
        ];
        let store1 = replay(&policy, &events).unwrap();
        let store2 = replay(&policy, &events).unwrap();
        let snap1 = store1.snapshot_decisions();
        let snap2 = store2.snapshot_decisions();
        assert_eq!(snap1.len(), snap2.len());
        for (id, d1) in &snap1 {
            let d2 = snap2.get(id).unwrap();
            assert_eq!(d1.decision_id, d2.decision_id);
            assert_eq!(d1.current_state, d2.current_state);
        }
    }

    #[test]
    fn policy_never_approve_no_execution_eligible() {
        let policy = NeverApprove;
        let mut store = KernelStore::new();
        let ev = signal_verified_event("e1", "d1", 1);
        let out = apply_event(&mut store, &policy, &ev).unwrap();
        assert_eq!(out.events.len(), 1);
        let d = store.get_decision("d1").unwrap();
        assert_eq!(d.current_state, DecisionState::Validated);
    }

    #[test]
    fn execution_confirmed_transitions_to_executed() {
        let policy = AlwaysApprove;
        let mut store = KernelStore::new();
        let _ = apply_event(&mut store, &policy, &signal_verified_event("e1", "d1", 1)).unwrap();
        // Kernel does not transition ELIGIBLE->EXECUTING; runtime does. So we need a decision in Executing.
        // Manually put decision in Executing for this test (kernel does not receive EXECUTE_ACTION).
        let mut d = store.get_decision("d1").unwrap().clone();
        d.current_state = DecisionState::Executing;
        store.set_decision(d);
        let ev = AeonEvent {
            metadata: meta("e2", "d1", 2),
            body: AeonEventPayload::ExecutionConfirmed(ExecutionConfirmedPayload {
                contract_id: "c1".into(),
                result_ref: "r1".into(),
            }),
        };
        let out = apply_event(&mut store, &policy, &ev).unwrap();
        assert_eq!(out.events.len(), 1);
        let d = store.get_decision("d1").unwrap();
        assert_eq!(d.current_state, DecisionState::Executed);
    }
}
