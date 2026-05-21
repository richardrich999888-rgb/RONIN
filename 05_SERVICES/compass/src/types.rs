use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentBehaviorState {
    pub agent_id: String,
    pub behavioral_embedding: Vec<f64>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TrajectorySignal {
    Diverging { velocity: f64 },
    Converging { velocity: f64 },
    Stable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftAlert {
    pub agent_id: String,
    pub distance: f64,
    pub trajectory: TrajectorySignal,
    pub detector_votes: u8,
    pub severity: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriftStatus {
    pub agent_id: String,
    pub drift_detected: bool,
    pub current_distance: f64,
    pub trajectory: TrajectorySignal,
    pub cusum_signal: bool,
    pub page_hinkley_signal: bool,
    pub embedding_signal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineInfo {
    pub agent_id: String,
    pub calibrated: bool,
    pub sample_count: u64,
    pub baseline_distance: f64,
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
    pub agents_tracked: usize,
}
