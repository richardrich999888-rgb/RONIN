use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmPolicy {
    pub swarm_id: String,
    pub max_unique_resources: u64,
    pub max_aggregate_cost_cents: u64,
    pub max_members: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmMemberUpdate {
    pub swarm_id: String,
    pub agent_id: String,
    pub resources_accessed: Vec<String>,
    pub cost_cents: u64,
    pub embedding: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmAggregateState {
    pub swarm_id: String,
    pub member_count: usize,
    pub approx_unique_resources: u64,
    pub aggregate_cost_cents: u64,
    pub policy_violations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwarmAlert {
    pub swarm_id: String,
    pub alert_type: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub swarms_tracked: usize }
