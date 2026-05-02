use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyFramework {
    pub name: String,
    pub jurisdiction: String,
    pub rules: Vec<PolicyRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRule {
    pub category: String,
    pub allowed: Vec<String>,
    pub denied: Vec<String>,
    pub max_retention_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationRequest {
    pub frameworks: Vec<PolicyFramework>,
    pub strategy: ReconciliationStrategy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ReconciliationStrategy { StrictestWins, Precedence, MostRestrictive }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciledPolicy {
    pub frameworks_applied: Vec<String>,
    pub strategy: ReconciliationStrategy,
    pub effective_rules: Vec<PolicyRule>,
    pub conflicts_resolved: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool }
