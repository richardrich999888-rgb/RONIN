use blake3::Hasher;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointRecord {
    pub agent_id: String,
    pub action_count: u64,
    pub embedding_hash: String,
    pub violation_count: u64,
    pub blake3_integrity: String,
    pub timestamp_ms: u64,
}

impl CheckpointRecord {
    pub fn new(
        agent_id: &str,
        action_count: u64,
        embedding_hash: &[u8; 32],
        violation_count: u64,
    ) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let embedding_hash_hex = hex::encode(embedding_hash);

        // Blake3 integrity over all fields
        let mut hasher = Hasher::new();
        hasher.update(agent_id.as_bytes());
        hasher.update(&action_count.to_le_bytes());
        hasher.update(embedding_hash);
        hasher.update(&violation_count.to_le_bytes());
        hasher.update(&ts.to_le_bytes());
        let integrity = hex::encode(hasher.finalize().as_bytes());

        Self {
            agent_id: agent_id.to_owned(),
            action_count,
            embedding_hash: embedding_hash_hex,
            violation_count,
            blake3_integrity: integrity,
            timestamp_ms: ts,
        }
    }

    /// Verify the blake3 integrity field is correct.
    pub fn verify_integrity(&self) -> bool {
        let embedding_bytes = match hex::decode(&self.embedding_hash) {
            Ok(b) => b,
            Err(_) => return false,
        };
        let mut hasher = Hasher::new();
        hasher.update(self.agent_id.as_bytes());
        hasher.update(&self.action_count.to_le_bytes());
        hasher.update(&embedding_bytes);
        hasher.update(&self.violation_count.to_le_bytes());
        hasher.update(&self.timestamp_ms.to_le_bytes());
        let expected = hex::encode(hasher.finalize().as_bytes());
        expected == self.blake3_integrity
    }
}
