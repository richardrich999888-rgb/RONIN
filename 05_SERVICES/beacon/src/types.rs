use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscalationClass {
    Critical,
    Urgent,
    Approval,
    Advisory,
}

impl EscalationClass {
    pub fn timeout_secs(&self) -> u64 {
        match self {
            Self::Critical  => 30,
            Self::Urgent    => 300,
            Self::Approval  => 1800,
            Self::Advisory  => 14400,
        }
    }
    pub fn deadman_action(&self) -> &'static str {
        match self {
            Self::Critical  => "kill_agent",
            Self::Urgent    => "restrict_read_only",
            Self::Approval  => "reject_action",
            Self::Advisory  => "log_continue",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscalationStatus { Active, Resolved, TimedOut, Cancelled }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscalationRequest {
    pub agent_id: String,
    pub class: EscalationClass,
    pub trigger_reason: String,
    pub delegation_depth: u32,
    pub root_principal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextPackage {
    pub summary: String,
    pub question: String,
    pub options: Vec<String>,
    pub default_action: String,
    pub behavioral_profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscalationRecord {
    pub escalation_id: String,
    pub agent_id: String,
    pub class: EscalationClass,
    pub trigger_reason: String,
    pub status: EscalationStatus,
    pub created_at_ms: u64,
    pub timeout_ms: u64,
    pub deadman_action: String,
    pub context_package: ContextPackage,
    pub delegation_depth: u32,
    pub root_principal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HumanResponse {
    pub escalation_id: String,
    pub action: String,
    pub responder: String,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub active_escalations: usize }
