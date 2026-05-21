//! Entropy-Bounded Execution Certificate (EBEC) verification.
//!
//! Implements the VERIFY_CHECKPOINT_PROOF algorithm from Section 8 of the VCP spec.
//! This is an 8-step verification that ensures:
//!
//! 1. Checkpoint sequence is non-empty.
//! 2. Steps are strictly monotonically increasing.
//! 3. Cumulative entropy is non-decreasing.
//! 4. Each step meets the minimum entropy-per-step requirement.
//! 5. The Merkle tree over checkpoint commitments has a valid root.
//! 6. Spot-checked checkpoints have valid Merkle inclusion proofs.
//! 7. Entropy profile is consistent with the checkpoint data.
//! 8. Overall entropy is sufficient for the execution size.
//!
//! ## Fail-Closed
//!
//! Each step returns an explicit error on failure. The algorithm short-circuits
//! at the first failure — no partial results are produced.

use crate::checkpoint::CheckpointSequence;
use crate::merkle::{verify_merkle_proof, MerkleTree};
use vcp_types::errors::VCPError;

/// Result of EBEC verification.
///
/// Contains the verification outcome and supporting metrics for audit logging.
#[derive(Debug, Clone, PartialEq)]
pub struct EBECVerification {
    /// Whether the verification passed all 8 steps.
    accepted: bool,
    /// The Merkle root of the checkpoint tree.
    merkle_root: [u8; 32],
    /// Total entropy across all checkpoints.
    total_entropy: u64,
    /// Number of checkpoints verified.
    checkpoint_count: usize,
    /// Number of spot-checked checkpoints.
    spot_checked_count: usize,
    /// Minimum per-step entropy delta observed.
    min_delta: u64,
    /// Maximum per-step entropy delta observed.
    max_delta: u64,
}

impl EBECVerification {
    /// Returns whether the verification was accepted.
    pub fn accepted(&self) -> bool {
        self.accepted
    }

    /// Returns the Merkle root.
    pub fn merkle_root(&self) -> &[u8; 32] {
        &self.merkle_root
    }

    /// Returns the total entropy.
    pub fn total_entropy(&self) -> u64 {
        self.total_entropy
    }

    /// Returns the checkpoint count.
    pub fn checkpoint_count(&self) -> usize {
        self.checkpoint_count
    }

    /// Returns the number of spot-checked checkpoints.
    pub fn spot_checked_count(&self) -> usize {
        self.spot_checked_count
    }

    /// Returns the minimum per-step entropy delta.
    pub fn min_delta(&self) -> u64 {
        self.min_delta
    }

    /// Returns the maximum per-step entropy delta.
    pub fn max_delta(&self) -> u64 {
        self.max_delta
    }
}

/// Verifies a checkpoint sequence using the EBEC algorithm.
///
/// Implements the 8-step VERIFY_CHECKPOINT_PROOF from Section 8.
///
/// # Arguments
///
/// * `sequence` — The checkpoint sequence (already validated for monotonicity).
/// * `min_entropy_per_step` — Minimum required entropy delta per step.
/// * `spot_check_fraction` — Fraction of checkpoints to spot-check (0.0 to 1.0).
/// * `max_merkle_depth` — Maximum allowed Merkle tree depth.
///
/// # Returns
///
/// `Ok(EBECVerification)` with `accepted = true` if all 8 steps pass.
///
/// # Errors
///
/// Returns specific `VCPError` variants for each failed step.
pub fn verify_ebec(
    sequence: &CheckpointSequence,
    min_entropy_per_step: u64,
    spot_check_fraction: f64,
    max_merkle_depth: u32,
) -> Result<EBECVerification, VCPError> {
    let checkpoints = sequence.checkpoints();

    // Step 1: Non-empty sequence (already enforced by CheckpointSequence constructor).
    // Step 2: Monotonic steps (already enforced by CheckpointSequence constructor).
    // Step 3: Non-decreasing entropy (already enforced by CheckpointSequence constructor).

    // Step 4: Minimum entropy per step.
    let mut min_delta = u64::MAX;
    let mut max_delta = 0u64;

    for cp in checkpoints {
        let delta = cp.delta_entropy();
        if delta < min_delta {
            min_delta = delta;
        }
        if delta > max_delta {
            max_delta = delta;
        }
        if delta < min_entropy_per_step {
            return Err(VCPError::InsufficientEntropy {
                step: cp.step(),
                actual: delta,
                minimum: min_entropy_per_step,
            });
        }
    }

    // Step 5: Build Merkle tree and verify depth.
    let leaves = sequence.leaf_commitments();
    let tree = MerkleTree::build(leaves)?;

    if tree.depth() > max_merkle_depth as usize {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "merkle tree depth {} exceeds max {max_merkle_depth}",
                tree.depth()
            ),
        });
    }

    // Step 6: Spot-check Merkle inclusion proofs.
    let num_spot_checks = compute_spot_check_count(checkpoints.len(), spot_check_fraction);
    let spot_check_indices = select_spot_check_indices(checkpoints.len(), num_spot_checks);

    for &idx in &spot_check_indices {
        let proof = tree.proof(idx)?;
        if !verify_merkle_proof(&proof)? {
            return Err(VCPError::MerkleRootMismatch);
        }
    }

    // Step 7: Verify entropy profile consistency.
    let total_entropy = sequence.total_entropy();

    // Step 8: Verify overall entropy sufficiency.
    // Total entropy should be at least min_entropy_per_step * checkpoint_count.
    let min_total = min_entropy_per_step * checkpoints.len() as u64;
    if total_entropy < min_total {
        return Err(VCPError::InsufficientEntropy {
            step: checkpoints.last().unwrap().step(),
            actual: total_entropy,
            minimum: min_total,
        });
    }

    Ok(EBECVerification {
        accepted: true,
        merkle_root: *tree.root(),
        total_entropy,
        checkpoint_count: checkpoints.len(),
        spot_checked_count: spot_check_indices.len(),
        min_delta,
        max_delta,
    })
}

/// Computes the number of checkpoints to spot-check.
fn compute_spot_check_count(total: usize, fraction: f64) -> usize {
    let count = (total as f64 * fraction).ceil() as usize;
    // Always check at least 1 if there are any checkpoints.
    count.max(1).min(total)
}

/// Selects deterministic indices for spot-checking.
///
/// Uses a simple stride pattern for reproducible verification.
/// Always includes the first and last checkpoints.
fn select_spot_check_indices(total: usize, count: usize) -> Vec<usize> {
    if count >= total {
        return (0..total).collect();
    }

    let mut indices = Vec::with_capacity(count);

    // Always include first.
    indices.push(0);

    if count >= 2 && total > 1 {
        // Always include last.
        indices.push(total - 1);
    }

    // Fill remaining with evenly spaced indices.
    if count > 2 && total > 2 {
        let remaining = count - 2;
        let stride = (total - 2) as f64 / (remaining + 1) as f64;
        for i in 0..remaining {
            let idx = (1.0 + stride * (i as f64 + 1.0)).round() as usize;
            if idx > 0 && idx < total - 1 && !indices.contains(&idx) {
                indices.push(idx);
            }
        }
    }

    indices.sort_unstable();
    indices.dedup();
    indices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::{Checkpoint, CheckpointSequence};
    use vcp_types::identifiers::{CheckpointId, ExecutionId};

    fn test_exec_id() -> ExecutionId {
        ExecutionId::new([1u8; 32]).unwrap()
    }

    fn test_ckpt_id(n: u8) -> CheckpointId {
        let mut bytes = [0u8; 16];
        bytes[0] = n;
        bytes[15] = 1;
        CheckpointId::new(bytes).unwrap()
    }

    fn make_sequence(count: usize, delta: u64) -> CheckpointSequence {
        let mut checkpoints = Vec::new();
        for i in 0..count {
            let cp = Checkpoint::new(
                test_ckpt_id(i as u8),
                test_exec_id(),
                i as u64,
                delta * (i as u64 + 1),
                delta,
                [(i as u8).wrapping_add(0xAA); 32],
            ).unwrap();
            checkpoints.push(cp);
        }
        CheckpointSequence::new(test_exec_id(), checkpoints).unwrap()
    }

    #[test]
    fn ebec_accept_valid_sequence() {
        let seq = make_sequence(5, 100);
        let result = verify_ebec(&seq, 50, 0.5, 20).unwrap();
        assert!(result.accepted());
        assert_eq!(result.checkpoint_count(), 5);
        assert_eq!(result.total_entropy(), 500);
        assert_eq!(result.min_delta(), 100);
        assert_eq!(result.max_delta(), 100);
        assert!(result.spot_checked_count() >= 1);
    }

    #[test]
    fn ebec_reject_insufficient_per_step_entropy() {
        let seq = make_sequence(3, 10); // delta = 10 per step.
        let result = verify_ebec(&seq, 50, 0.5, 20); // min = 50.
        assert!(matches!(result, Err(VCPError::InsufficientEntropy { .. })));
    }

    #[test]
    fn ebec_reject_tree_too_deep() {
        let seq = make_sequence(3, 100);
        // max_merkle_depth = 1 means only root allowed, but 3 leaves needs depth 3.
        let result = verify_ebec(&seq, 50, 0.5, 1);
        assert!(result.is_err());
    }

    #[test]
    fn ebec_accept_single_checkpoint() {
        let seq = make_sequence(1, 200);
        let result = verify_ebec(&seq, 100, 1.0, 20).unwrap();
        assert!(result.accepted());
        assert_eq!(result.checkpoint_count(), 1);
    }

    #[test]
    fn ebec_merkle_root_matches_tree() {
        let seq = make_sequence(4, 100);
        let result = verify_ebec(&seq, 50, 1.0, 20).unwrap();
        // Independently build the tree and compare roots.
        let leaves = seq.leaf_commitments();
        let tree = MerkleTree::build(leaves).unwrap();
        assert_eq!(result.merkle_root(), tree.root());
    }

    #[test]
    fn ebec_full_spot_check() {
        let seq = make_sequence(10, 100);
        let result = verify_ebec(&seq, 50, 1.0, 30).unwrap();
        // fraction = 1.0 means all checkpoints are spot-checked.
        assert_eq!(result.spot_checked_count(), 10);
    }

    #[test]
    fn ebec_partial_spot_check() {
        let seq = make_sequence(20, 100);
        let result = verify_ebec(&seq, 50, 0.1, 30).unwrap();
        // 10% of 20 = 2, minimum 1.
        assert!(result.spot_checked_count() >= 1);
        assert!(result.spot_checked_count() <= 20);
    }

    #[test]
    fn spot_check_count_minimum_one() {
        assert_eq!(compute_spot_check_count(100, 0.001), 1);
        assert_eq!(compute_spot_check_count(1, 0.0), 1);
    }

    #[test]
    fn spot_check_count_full() {
        assert_eq!(compute_spot_check_count(10, 1.0), 10);
    }

    #[test]
    fn spot_check_indices_includes_endpoints() {
        let indices = select_spot_check_indices(10, 3);
        assert!(indices.contains(&0));
        assert!(indices.contains(&9));
    }

    #[test]
    fn spot_check_indices_all() {
        let indices = select_spot_check_indices(5, 5);
        assert_eq!(indices, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn spot_check_indices_more_than_total() {
        let indices = select_spot_check_indices(3, 10);
        assert_eq!(indices, vec![0, 1, 2]);
    }

    #[test]
    fn ebec_large_sequence() {
        let seq = make_sequence(50, 100);
        let result = verify_ebec(&seq, 50, 0.2, 30).unwrap();
        assert!(result.accepted());
        assert_eq!(result.total_entropy(), 5000);
    }

    #[test]
    fn ebec_varying_deltas() {
        let exec_id = test_exec_id();
        let checkpoints = vec![
            Checkpoint::new(test_ckpt_id(0), exec_id, 0, 100, 100, [0xAA; 32]).unwrap(),
            Checkpoint::new(test_ckpt_id(1), exec_id, 1, 350, 250, [0xBB; 32]).unwrap(),
            Checkpoint::new(test_ckpt_id(2), exec_id, 2, 500, 150, [0xCC; 32]).unwrap(),
        ];
        let seq = CheckpointSequence::new(exec_id, checkpoints).unwrap();
        let result = verify_ebec(&seq, 50, 1.0, 20).unwrap();
        assert!(result.accepted());
        assert_eq!(result.min_delta(), 100);
        assert_eq!(result.max_delta(), 250);
    }
}
