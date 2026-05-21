//! AEON canonical event schema — Rust mirror
//!
//! Every AEON event is immutable and carries metadata required for deterministic
//! ordering and causal replay. Kernel and services MUST derive state from the
//! event stream only (replay safety: no dynamic timestamps in state logic).
//!
//! Event contract:
//! - Kernel ACCEPTS only: SignalVerified, TimeTick, ExecutionConfirmed, ExecutionFailed
//! - Execution Runtime ACCEPTS only: ExecuteAction
//! - Verification layer EMITS only: SignalVerified
//!
//! RFC-AEON-0001 through RFC-AEON-0011. Aligns with libs/event-schema (TypeScript).

use serde::{Deserialize, Serialize};

/// Protocol version. Bump on breaking schema changes.
pub const PROTOCOL_VERSION: &str = "1.0";

/// Metadata on every AEON event. Immutable once emitted.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventMetadata {
    pub event_id: String,
    pub decision_id: String,
    pub nonce: u64,
    /// Epoch milliseconds. For replay: state logic MUST use this, not system time.
    pub timestamp: i64,
    pub payload_hash: String,
    pub protocol_version: String,
    pub origin_did: String,
    /// Hash of previous event in causal chain; empty for genesis.
    pub previous_event_hash: String,
}

/// Decision state for STATE_CHANGED payload (mirrors common-types).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DecisionState {
    Proposed,
    Validated,
    Eligible,
    Executing,
    Executed,
    Failed,
}

// --- Payload types (deterministic) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalReceivedPayload {
    pub source: String,
    pub raw_ref: String,
    pub payload_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalVerifiedPayload {
    pub payload_hash: String,
    pub confidence_score: f64,
    pub verification_flag: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateChangedPayload {
    pub previous_state: DecisionState,
    pub new_state: DecisionState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyDecisionPayload {
    pub policy_id: String,
    #[serde(rename = "outcome")]
    pub outcome: PolicyOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PolicyOutcome {
    Allow,
    Deny,
    Delay,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionEligiblePayload {
    pub contract_id: String,
    pub payload_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteActionPayload {
    pub contract_id: String,
    pub payload_hash: String,
    pub policy_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionConfirmedPayload {
    pub contract_id: String,
    pub result_ref: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionFailedPayload {
    pub contract_id: String,
    pub error_code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceAccountedPayload {
    pub contract_id: String,
    pub resource_type: String,
    pub amount: u64,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerAppendedPayload {
    pub node_type: String,
    pub node_id: String,
    pub previous_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryCapturedPayload {
    pub metric_name: String,
    pub value: f64,
    pub dimensions: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeTickPayload {
    pub tick_id: String,
    pub epoch_ms: i64,
}

/// Canonical AEON event enum. Single source of truth for protocol events.
/// JSON shape matches TypeScript: { "metadata", "type", "payload" }.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AeonEventPayload {
    SignalReceived(SignalReceivedPayload),
    SignalVerified(SignalVerifiedPayload),
    StateChanged(StateChangedPayload),
    PolicyDecision(PolicyDecisionPayload),
    ExecutionEligible(ExecutionEligiblePayload),
    ExecuteAction(ExecuteActionPayload),
    ExecutionConfirmed(ExecutionConfirmedPayload),
    ExecutionFailed(ExecutionFailedPayload),
    ResourceAccounted(ResourceAccountedPayload),
    LedgerAppended(LedgerAppendedPayload),
    TelemetryCaptured(TelemetryCapturedPayload),
    TimeTick(TimeTickPayload),
}

/// Top-level event wire format (TS-compatible: metadata at top level).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AeonEvent {
    pub metadata: EventMetadata,
    #[serde(flatten)]
    pub body: AeonEventPayload,
}

/// Event types the kernel accepts as input. Reject others at boundary.
pub fn kernel_accepted(event: &AeonEvent) -> bool {
    matches!(
        event.body,
        AeonEventPayload::SignalVerified(_)
            | AeonEventPayload::TimeTick(_)
            | AeonEventPayload::ExecutionConfirmed(_)
            | AeonEventPayload::ExecutionFailed(_)
    )
}

/// Event types the execution runtime accepts as input.
pub fn runtime_accepted(event: &AeonEvent) -> bool {
    matches!(event.body, AeonEventPayload::ExecuteAction(_))
}

/// JSON encoding for event stream. Binary encoding: use bincode/cbor on same structs later.
impl AeonEvent {
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_verified_is_kernel_accepted() {
        let ev = AeonEvent {
            metadata: EventMetadata {
                event_id: "e1".into(),
                decision_id: "d1".into(),
                nonce: 1,
                timestamp: 0,
                payload_hash: "h1".into(),
                protocol_version: PROTOCOL_VERSION.into(),
                origin_did: "did:key:z6".into(),
                previous_event_hash: "".into(),
            },
            body: AeonEventPayload::SignalVerified(SignalVerifiedPayload {
                payload_hash: "h1".into(),
                confidence_score: 0.9,
                verification_flag: true,
            }),
        };
        assert!(kernel_accepted(&ev));
    }

    #[test]
    fn execute_action_is_runtime_accepted() {
        let ev = AeonEvent {
            metadata: EventMetadata {
                event_id: "e2".into(),
                decision_id: "d1".into(),
                nonce: 2,
                timestamp: 0,
                payload_hash: "h2".into(),
                protocol_version: PROTOCOL_VERSION.into(),
                origin_did: "did:key:z6".into(),
                previous_event_hash: "".into(),
            },
            body: AeonEventPayload::ExecuteAction(ExecuteActionPayload {
                contract_id: "c1".into(),
                payload_hash: "h2".into(),
                policy_token: "tok".into(),
            }),
        };
        assert!(runtime_accepted(&ev));
    }

    #[test]
    fn roundtrip_json() {
        let ev = AeonEvent {
            metadata: EventMetadata {
                event_id: "tick_0".into(),
                decision_id: "".into(),
                nonce: 0,
                timestamp: 1700000000000,
                payload_hash: "".into(),
                protocol_version: PROTOCOL_VERSION.into(),
                origin_did: "system".into(),
                previous_event_hash: "".into(),
            },
            body: AeonEventPayload::TimeTick(TimeTickPayload {
                tick_id: "tick_0".into(),
                epoch_ms: 1700000000000,
            }),
        };
        let json = ev.to_json().unwrap();
        let back = AeonEvent::from_json(&json).unwrap();
        assert!(matches!(back.body, AeonEventPayload::TimeTick(_)));
    }
}
