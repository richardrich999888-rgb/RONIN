use std::time::{SystemTime, UNIX_EPOCH};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use crate::types::{AttestRequest, TrainingAttestation};

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

/// Compute the identity-bound chain hash over all attestation fields (NM-T1).
pub fn compute_chain_hash(req: &AttestRequest) -> String {
    let ft_hashes: String = req.fine_tune_history.iter().map(|f| f.dataset_hash.as_str()).collect::<Vec<_>>().join("|");
    let input = format!(
        "{}|{}|{}|{}|{}",
        req.agent_id, req.model_hash, req.training_data.hash, ft_hashes, req.attester
    );
    hex::encode(Sha256::digest(input.as_bytes()))
}

pub fn create_attestation(req: &AttestRequest) -> TrainingAttestation {
    TrainingAttestation {
        attestation_id: format!("att_{}", &Uuid::new_v4().to_string().replace('-', "")[..12]),
        agent_id: req.agent_id.clone(),
        model_hash: req.model_hash.clone(),
        training_data: req.training_data.clone(),
        fine_tune_history: req.fine_tune_history.clone(),
        attester: req.attester.clone(),
        created_at_ms: now_ms(),
        chain_hash: compute_chain_hash(req),
    }
}
