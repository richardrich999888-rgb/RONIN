use serde::{Deserialize, Serialize};

pub type AgentId = String;
pub type PolicyHash = String;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EnforcementVerdict {
    Allow,
    Warn,
    Deny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentAction {
    pub agent_id: AgentId,
    pub action_type: String,
    pub resource: String,
    pub method: String,
    pub data_volume: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRegistration {
    pub pdl_source: String,
    pub agent_id: AgentId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRegistrationResponse {
    pub policy_hash: PolicyHash,
    pub bytecode_len: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentStatusResponse {
    pub agent_id: AgentId,
    pub is_alive: bool,
    pub policy_hash: Option<PolicyHash>,
    pub violation_count: u64,
    pub behavioral_state_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KillRequest {
    pub reason: String,
    pub root_principal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateRequest {
    pub action: AgentAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluateResponse {
    pub verdict: EnforcementVerdict,
    pub reason: Option<String>,
    pub eval_us: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse {
    pub ready: bool,
    pub agents_monitored: usize,
}
