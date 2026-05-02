use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FineTuneRecord {
    pub run_id: String,
    pub dataset_hash: String,
    pub timestamp_ms: u64,
    pub delta_description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataManifest {
    pub dataset_id: String,
    pub hash: String,
    pub source: String,
    pub records: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingAttestation {
    pub attestation_id: String,
    pub agent_id: String,
    pub model_hash: String,
    pub training_data: DataManifest,
    pub fine_tune_history: Vec<FineTuneRecord>,
    pub attester: String,
    pub created_at_ms: u64,
    pub chain_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttestRequest {
    pub agent_id: String,
    pub model_hash: String,
    pub training_data: DataManifest,
    pub fine_tune_history: Vec<FineTuneRecord>,
    pub attester: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub attestations: usize }
