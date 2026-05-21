use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StakeRecord {
    pub agent_id: String,
    pub amount_cents: u64,
    pub currency: String,
    pub locked_until_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostEntry {
    pub agent_id: String,
    pub delegation_chain: Vec<String>,
    pub amount_cents: u64,
    pub description: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlashEvent {
    pub slash_id: String,
    pub agent_id: String,
    pub amount_cents: u64,
    pub trigger: String,
    pub evidence: String,
    pub beneficiary: String,
    pub appeal_deadline_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetStatus {
    pub agent_id: String,
    pub total_cost_cents: u64,
    pub budget_cents: u64,
    pub exhausted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub agents_tracked: usize }
