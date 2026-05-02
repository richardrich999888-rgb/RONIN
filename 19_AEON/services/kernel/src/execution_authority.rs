//! AEON Kernel — Execution authority interface
//!
//! Abstract contract for policy approval. The kernel does NOT implement
//! policy logic; it only calls this interface to determine VALIDATED → ELIGIBLE.
//! Policy engine (external) implements PolicyApproval. Keeps kernel isolated.
//!
//! RFC-AEON-0005: Policy Engine & Execution Governance (interface only here).

use crate::decision_model::Decision;

/// Policy approval contract. Implemented by the policy engine (outside kernel).
/// Kernel calls this to decide whether VALIDATED → ELIGIBLE is allowed.
///
/// Determinism: For replay, the same Decision must yield the same result.
/// Implementations must be pure w.r.t. Decision (e.g. use policy_ref + threshold only,
/// or a deterministic policy cache keyed by decision_id).
pub trait PolicyApproval: Send + Sync {
    /// Returns true iff the decision is approved for execution eligibility.
    /// Called only when decision.current_state == Validated and threshold is met.
    fn is_approved(&self, decision: &Decision) -> bool;
}

/// No-op implementation: never approve. Used for testing or when policy is disabled.
impl PolicyApproval for () {
    fn is_approved(&self, _: &Decision) -> bool {
        false
    }
}
