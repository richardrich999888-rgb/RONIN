use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RollbackStep {
    ReverseApiCall { resource: String, original_method: String, idempotency_key: String },
    DataRestore { resource: String, snapshot_ref: String },
    Notification { recipients: Vec<String>, message: String },
    Compensate { from: String, to: String, amount_cents: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RollbackStatus { Pending, InProgress, Complete, Failed }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackPlan {
    pub rollback_id: String,
    pub agent_id: String,
    pub steps: Vec<RollbackStep>,
    pub status: RollbackStatus,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackRequest {
    pub agent_id: String,
    pub action_ids: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub pending_rollbacks: usize }
