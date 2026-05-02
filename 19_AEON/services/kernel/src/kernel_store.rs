//! AEON Kernel — In-memory event-sourced state
//!
//! State is not stored directly; it is derived from applied events.
//! - decisions: current Decision per decision_id (derived from event stream).
//! - last_nonce: last applied nonce per decision_id (enforces order).
//! - applied_event_ids: set of event_ids already applied (idempotency: same event twice = no-op).
//!
//! REPLAY: replay(events) clears store and applies events in order; result is
//! identical to applying the same events in the same order from an empty store.
//! No system time or external state used.

use std::collections::{HashMap, HashSet};

use crate::decision_model::Decision;

/// In-memory store keyed by decision_id. Event-sourced: state derived from applied events.
#[derive(Debug, Default)]
pub struct KernelStore {
    /// Current decision state per decision_id.
    decisions: HashMap<String, Decision>,
    /// Last applied nonce per decision_id. Next event for that decision must have nonce == last + 1.
    last_nonce: HashMap<String, u64>,
    /// Event IDs already applied. Duplicate event_id => idempotent no-op.
    applied_event_ids: HashSet<String>,
}

impl KernelStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true iff this event_id was already applied (idempotency).
    pub fn already_applied(&self, event_id: &str) -> bool {
        self.applied_event_ids.contains(event_id)
    }

    /// Returns expected next nonce for decision_id (last_nonce + 1, or 0 if new).
    pub fn expected_nonce(&self, decision_id: &str) -> u64 {
        self.last_nonce.get(decision_id).copied().unwrap_or(0).saturating_add(1)
    }

    /// Get current decision if any.
    pub fn get_decision(&self, decision_id: &str) -> Option<&Decision> {
        self.decisions.get(decision_id)
    }

    /// Get current decision mut (for transition application). Caller must have passed guards.
    pub fn get_decision_mut(&mut self, decision_id: &str) -> Option<&mut Decision> {
        self.decisions.get_mut(decision_id)
    }

    /// Insert or replace decision (e.g. after creating from SIGNAL_VERIFIED).
    pub fn set_decision(&mut self, decision: Decision) {
        let id = decision.decision_id.clone();
        self.last_nonce.insert(id.clone(), decision.nonce);
        self.decisions.insert(id, decision);
    }

    /// Record that an event was applied. Updates last_nonce for the decision.
    /// Call after applying transition. Idempotency: call only once per event_id.
    pub fn mark_applied(&mut self, event_id: String, decision_id: &str, nonce: u64) {
        self.applied_event_ids.insert(event_id);
        self.last_nonce.insert(decision_id.to_string(), nonce);
    }

    /// Mark event_id as applied (idempotency e.g. TIME_TICK). Does not update decision.
    pub fn mark_event_applied(&mut self, event_id: String) {
        self.applied_event_ids.insert(event_id);
    }

    /// Update existing decision in place (state transition). Caller must have passed guards.
    pub fn update_decision_state(&mut self, decision_id: &str, nonce: u64, decision: Decision) {
        self.last_nonce.insert(decision_id.to_string(), nonce);
        self.decisions.insert(decision_id.to_string(), decision);
    }

    /// Replay: clear and apply a sequence of (event_id, decision_id, nonce, decision_after).
    /// Used to reconstruct state from event log. REPLAY SAFETY: same events => same state.
    /// Caller is responsible for producing (event_id, decision_id, nonce, decision) from events;
    /// this method only applies the updates in order.
    pub fn replay_apply(
        &mut self,
        updates: impl IntoIterator<Item = (String, String, u64, Decision)>,
    ) {
        self.decisions.clear();
        self.last_nonce.clear();
        self.applied_event_ids.clear();
        for (event_id, decision_id, nonce, decision) in updates {
            self.applied_event_ids.insert(event_id);
            self.last_nonce.insert(decision_id.clone(), nonce);
            self.decisions.insert(decision_id, decision);
        }
    }

    /// Snapshot current state (for tests: compare after replay).
    pub fn snapshot_decisions(&self) -> HashMap<String, Decision> {
        self.decisions.clone()
    }
}
