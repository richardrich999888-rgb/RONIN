use std::collections::HashMap;
use sha2::{Digest, Sha256};
use crate::types::AgentAction;

/// Exponential moving average behavioral embedding (128-dimensional).
/// Updated per agent action. Must complete in <5µs.
pub struct BehaviorTracker {
    pub embedding: [f64; 128],
    pub baseline: [f64; 128],
    pub action_count: u64,
    action_rates: HashMap<String, u64>,
    alpha: f64, // EMA decay factor
}

impl BehaviorTracker {
    pub fn new() -> Self {
        Self {
            embedding: [0.0f64; 128],
            baseline: [0.0f64; 128],
            action_count: 0,
            action_rates: HashMap::new(),
            alpha: 0.01,
        }
    }

    /// Update embedding with a new action. Returns updated state hash.
    pub fn update(&mut self, action: &AgentAction) -> [u8; 32] {
        self.action_count += 1;
        *self.action_rates
            .entry(action.action_type.clone())
            .or_insert(0) += 1;

        // Feature-hash the action into the embedding vector.
        // Each action type hashes to a bucket in [0, 128).
        let bucket = (fnv1a_hash(&action.resource) % 128) as usize;
        let resource_bucket = (fnv1a_hash(&action.action_type) % 64) as usize;
        let method_bucket = (fnv1a_hash(&action.method) % 32) as usize;
        let vol_bucket = ((action.data_volume / 100) % 32) as usize;

        // EMA update: embedding[i] = alpha * new_signal + (1 - alpha) * embedding[i]
        self.embedding[bucket] =
            self.alpha * 1.0 + (1.0 - self.alpha) * self.embedding[bucket];
        self.embedding[resource_bucket + 64] =
            self.alpha * 1.0 + (1.0 - self.alpha) * self.embedding[resource_bucket + 64];
        self.embedding[method_bucket + 64 + 32] =
            self.alpha * 1.0 + (1.0 - self.alpha) * self.embedding[method_bucket + 64 + 32];
        let vol_idx = (vol_bucket + 64 + 32 + 16) % 128;
        self.embedding[vol_idx] =
            self.alpha * 1.0 + (1.0 - self.alpha) * self.embedding[vol_idx];

        self.state_hash()
    }

    /// Seal the current embedding as the baseline (after calibration).
    pub fn seal_baseline(&mut self) {
        self.baseline = self.embedding;
    }

    /// Cosine distance from baseline ∈ [0, 2].
    pub fn cosine_distance_from_baseline(&self) -> f64 {
        cosine_distance(&self.embedding, &self.baseline)
    }

    /// SHA-256 hash of current embedding (for state integrity).
    pub fn state_hash(&self) -> [u8; 32] {
        let bytes: Vec<u8> = self
            .embedding
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        Sha256::digest(&bytes).into()
    }
}

impl Default for BehaviorTracker {
    fn default() -> Self {
        Self::new()
    }
}

pub fn cosine_distance(a: &[f64; 128], b: &[f64; 128]) -> f64 {
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let norm_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    1.0 - (dot / (norm_a * norm_b))
}

fn fnv1a_hash(s: &str) -> u64 {
    let mut hash: u64 = 14695981039346656037;
    for byte in s.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}
