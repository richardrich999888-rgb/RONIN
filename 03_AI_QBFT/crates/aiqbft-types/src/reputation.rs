//! Reputation types for AI-QBFT.
//!
//! Reputation scores are provided by the external AI service (Python process)
//! and committed per-epoch via Merkle root. The consensus engine treats them
//! as opaque f64 values in [0.0, 1.0] — it never computes or modifies them.
//! This is a LIVENESS parameter under SLST classification.

use crate::crypto::Hash256;
use crate::validator::ValidatorId;

/// A single validator's reputation score for a given epoch.
///
/// Score is in [0.0, 1.0] where:
/// - 0.0 = worst possible reputation
/// - 0.5 = neutral / default for unknown validators
/// - 1.0 = perfect reputation
#[derive(Clone, Debug, PartialEq)]
pub struct ReputationScore {
    /// The validator this score belongs to.
    pub validator_id: ValidatorId,
    /// Reputation value in [0.0, 1.0].
    pub score: f64,
    /// Epoch at which this score was committed.
    pub epoch: u64,
}

impl ReputationScore {
    /// Create a new reputation score.
    ///
    /// # Arguments
    ///
    /// * `validator_id` - The validator this score is for.
    /// * `score` - Value in [0.0, 1.0]. Clamped if out of range.
    /// * `epoch` - The epoch this score applies to.
    pub fn new(validator_id: ValidatorId, score: f64, epoch: u64) -> Self {
        Self {
            validator_id,
            score: score.clamp(0.0, 1.0),
            epoch,
        }
    }

    /// Default reputation score (0.5) for validators without history.
    pub fn default_for(validator_id: ValidatorId, epoch: u64) -> Self {
        Self {
            validator_id,
            score: 0.5,
            epoch,
        }
    }
}

/// Snapshot of all reputation scores for a given epoch, committed via Merkle root.
/// Once committed, scores are immutable for the entire epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct ReputationSnapshot {
    /// Epoch these scores apply to.
    pub epoch: u64,
    /// Per-validator scores, ordered by validator set canonical ordering.
    pub scores: Vec<ReputationScore>,
    /// Merkle root over the scores, committed at epoch start.
    /// All validators must agree on this root for VAIC verification.
    pub merkle_root: Hash256,
}
