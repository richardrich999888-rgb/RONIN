//! Checkpoint data structures for execution trace verification.
//!
//! A checkpoint captures the state of an AI model execution at a specific
//! point in time. The sequence of checkpoints forms a verifiable execution
//! trace when organized into a Merkle tree with entropy receipts.
//!
//! ## Invariants
//!
//! - Steps are strictly monotonically increasing within a sequence.
//! - Cumulative entropy is non-decreasing (second law of thermodynamics).
//! - Each checkpoint has a binding commitment to its state.

use sha2::{Digest, Sha256};
use vcp_types::errors::VCPError;
use vcp_types::identifiers::{CheckpointId, ExecutionId};

/// A single checkpoint in an execution trace.
///
/// Captures the execution state, entropy measurement, and binding commitment
/// at a specific step number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Checkpoint {
    /// Unique identifier for this checkpoint.
    checkpoint_id: CheckpointId,
    /// The execution this checkpoint belongs to.
    execution_id: ExecutionId,
    /// Step number (zero-indexed, strictly increasing).
    step: u64,
    /// Cumulative entropy at this step (discrete units).
    cumulative_entropy: u64,
    /// Entropy delta since the previous step.
    delta_entropy: u64,
    /// SHA-256 commitment to the execution state at this step.
    state_commitment: [u8; 32],
    /// Combined commitment binding all checkpoint fields.
    binding_commitment: [u8; 32],
}

impl Checkpoint {
    /// Creates a new checkpoint.
    ///
    /// # Arguments
    ///
    /// * `checkpoint_id` — Unique ID for this checkpoint.
    /// * `execution_id` — The execution this belongs to.
    /// * `step` — Zero-indexed step number.
    /// * `cumulative_entropy` — Total entropy from start to this step.
    /// * `delta_entropy` — Entropy produced since the previous step.
    /// * `state_commitment` — SHA-256 commitment to the execution state.
    ///
    /// # Errors
    ///
    /// - `VCPError::CanonicalOverflow` if `cumulative_entropy < delta_entropy`
    ///   at steps > 0 (physically impossible).
    pub fn new(
        checkpoint_id: CheckpointId,
        execution_id: ExecutionId,
        step: u64,
        cumulative_entropy: u64,
        delta_entropy: u64,
        state_commitment: [u8; 32],
    ) -> Result<Self, VCPError> {
        if step > 0 && cumulative_entropy < delta_entropy {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "cumulative entropy {cumulative_entropy} < delta {delta_entropy} at step {step}"
                ),
            });
        }

        let binding_commitment = compute_binding_commitment(
            &checkpoint_id,
            &execution_id,
            step,
            cumulative_entropy,
            delta_entropy,
            &state_commitment,
        );

        Ok(Self {
            checkpoint_id,
            execution_id,
            step,
            cumulative_entropy,
            delta_entropy,
            state_commitment,
            binding_commitment,
        })
    }

    /// Returns the checkpoint identifier.
    pub fn checkpoint_id(&self) -> &CheckpointId {
        &self.checkpoint_id
    }

    /// Returns the execution identifier.
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }

    /// Returns the step number.
    pub fn step(&self) -> u64 {
        self.step
    }

    /// Returns the cumulative entropy at this step.
    pub fn cumulative_entropy(&self) -> u64 {
        self.cumulative_entropy
    }

    /// Returns the entropy delta since the previous step.
    pub fn delta_entropy(&self) -> u64 {
        self.delta_entropy
    }

    /// Returns the state commitment.
    pub fn state_commitment(&self) -> &[u8; 32] {
        &self.state_commitment
    }

    /// Returns the binding commitment over all checkpoint fields.
    pub fn binding_commitment(&self) -> &[u8; 32] {
        &self.binding_commitment
    }
}

/// An ordered sequence of checkpoints forming an execution trace.
///
/// Enforces the invariants:
/// - Steps are strictly monotonically increasing.
/// - Cumulative entropy is non-decreasing.
#[derive(Debug, Clone)]
pub struct CheckpointSequence {
    /// The execution all checkpoints belong to.
    execution_id: ExecutionId,
    /// Ordered checkpoints.
    checkpoints: Vec<Checkpoint>,
}

impl CheckpointSequence {
    /// Creates a new checkpoint sequence from an ordered list.
    ///
    /// # Errors
    ///
    /// - `VCPError::EmptyInput` if `checkpoints` is empty.
    /// - `VCPError::CheckpointsNotMonotonic` if steps are not strictly increasing.
    /// - `VCPError::EntropyNotMonotonic` if cumulative entropy decreases.
    /// - `VCPError::CanonicalOverflow` if execution IDs don't all match.
    pub fn new(
        execution_id: ExecutionId,
        checkpoints: Vec<Checkpoint>,
    ) -> Result<Self, VCPError> {
        if checkpoints.is_empty() {
            return Err(VCPError::EmptyInput {
                operation: "checkpoint_sequence",
            });
        }

        // Verify all checkpoints belong to the same execution.
        for (i, cp) in checkpoints.iter().enumerate() {
            if cp.execution_id() != &execution_id {
                return Err(VCPError::CanonicalOverflow {
                    description: format!(
                        "checkpoint[{i}] execution_id mismatch"
                    ),
                });
            }
        }

        // Verify monotonicity of steps and entropy.
        for window in checkpoints.windows(2) {
            if window[1].step() <= window[0].step() {
                return Err(VCPError::CheckpointsNotMonotonic);
            }
            if window[1].cumulative_entropy() < window[0].cumulative_entropy() {
                return Err(VCPError::EntropyNotMonotonic);
            }
        }

        Ok(Self {
            execution_id,
            checkpoints,
        })
    }

    /// Returns the execution ID.
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }

    /// Returns the checkpoints in order.
    pub fn checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }

    /// Returns the number of checkpoints.
    pub fn len(&self) -> usize {
        self.checkpoints.len()
    }

    /// Returns `true` if the sequence is empty (should never be true due to constructor validation).
    pub fn is_empty(&self) -> bool {
        self.checkpoints.is_empty()
    }

    /// Returns the total entropy (cumulative entropy of the last checkpoint).
    pub fn total_entropy(&self) -> u64 {
        self.checkpoints
            .last()
            .map(|cp| cp.cumulative_entropy())
            .unwrap_or(0)
    }

    /// Returns the binding commitments of all checkpoints (for Merkle tree leaves).
    pub fn leaf_commitments(&self) -> Vec<[u8; 32]> {
        self.checkpoints
            .iter()
            .map(|cp| *cp.binding_commitment())
            .collect()
    }
}

/// Computes the binding commitment for a checkpoint.
fn compute_binding_commitment(
    checkpoint_id: &CheckpointId,
    execution_id: &ExecutionId,
    step: u64,
    cumulative_entropy: u64,
    delta_entropy: u64,
    state_commitment: &[u8; 32],
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-CHECKPOINT/");
    hasher.update(checkpoint_id.as_bytes());
    hasher.update(execution_id.as_bytes());
    hasher.update(step.to_le_bytes());
    hasher.update(cumulative_entropy.to_le_bytes());
    hasher.update(delta_entropy.to_le_bytes());
    hasher.update(state_commitment);
    let result = hasher.finalize();
    let mut commitment = [0u8; 32];
    commitment.copy_from_slice(&result);
    commitment
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_exec_id() -> ExecutionId {
        ExecutionId::new([1u8; 32]).unwrap()
    }

    fn test_ckpt_id(n: u8) -> CheckpointId {
        let mut bytes = [0u8; 16];
        bytes[0] = n;
        bytes[15] = 1; // Ensure non-zero.
        CheckpointId::new(bytes).unwrap()
    }

    fn make_checkpoint(step: u64, cum_entropy: u64, delta: u64) -> Checkpoint {
        Checkpoint::new(
            test_ckpt_id(step as u8),
            test_exec_id(),
            step,
            cum_entropy,
            delta,
            [0xAA; 32],
        ).unwrap()
    }

    #[test]
    fn checkpoint_creation_valid() {
        let cp = make_checkpoint(0, 100, 100);
        assert_eq!(cp.step(), 0);
        assert_eq!(cp.cumulative_entropy(), 100);
        assert_eq!(cp.delta_entropy(), 100);
        assert_ne!(cp.binding_commitment(), &[0u8; 32]);
    }

    #[test]
    fn checkpoint_rejects_impossible_entropy() {
        let result = Checkpoint::new(
            test_ckpt_id(1),
            test_exec_id(),
            5,   // step > 0
            10,  // cumulative
            20,  // delta > cumulative
            [0; 32],
        );
        assert!(result.is_err());
    }

    #[test]
    fn checkpoint_step_zero_any_entropy() {
        let cp = Checkpoint::new(
            test_ckpt_id(1),
            test_exec_id(),
            0,
            50,
            50,
            [0; 32],
        ).unwrap();
        assert_eq!(cp.step(), 0);
    }

    #[test]
    fn checkpoint_binding_deterministic() {
        let cp1 = make_checkpoint(0, 100, 100);
        let cp2 = make_checkpoint(0, 100, 100);
        assert_eq!(cp1.binding_commitment(), cp2.binding_commitment());
    }

    #[test]
    fn checkpoint_binding_varies_with_step() {
        let cp1 = Checkpoint::new(
            test_ckpt_id(1), test_exec_id(), 0, 100, 100, [0xAA; 32],
        ).unwrap();
        let cp2 = Checkpoint::new(
            test_ckpt_id(1), test_exec_id(), 1, 200, 100, [0xAA; 32],
        ).unwrap();
        assert_ne!(cp1.binding_commitment(), cp2.binding_commitment());
    }

    #[test]
    fn sequence_creation_valid() {
        let checkpoints = vec![
            make_checkpoint(0, 100, 100),
            make_checkpoint(1, 200, 100),
            make_checkpoint(2, 350, 150),
        ];
        let seq = CheckpointSequence::new(test_exec_id(), checkpoints).unwrap();
        assert_eq!(seq.len(), 3);
        assert_eq!(seq.total_entropy(), 350);
    }

    #[test]
    fn sequence_rejects_empty() {
        let result = CheckpointSequence::new(test_exec_id(), vec![]);
        assert!(result.is_err());
    }

    #[test]
    fn sequence_rejects_non_monotonic_steps() {
        let checkpoints = vec![
            make_checkpoint(0, 100, 100),
            make_checkpoint(0, 200, 100), // Same step as previous.
        ];
        let result = CheckpointSequence::new(test_exec_id(), checkpoints);
        assert!(matches!(result, Err(VCPError::CheckpointsNotMonotonic)));
    }

    #[test]
    fn sequence_rejects_decreasing_steps() {
        let checkpoints = vec![
            make_checkpoint(5, 500, 100),
            make_checkpoint(3, 600, 100), // Step decreases.
        ];
        let result = CheckpointSequence::new(test_exec_id(), checkpoints);
        assert!(matches!(result, Err(VCPError::CheckpointsNotMonotonic)));
    }

    #[test]
    fn sequence_rejects_decreasing_entropy() {
        let checkpoints = vec![
            make_checkpoint(0, 200, 200),
            make_checkpoint(1, 150, 50), // Cumulative entropy decreased!
        ];
        // Note: this specific case won't be caught by Checkpoint::new because
        // 150 >= 50. But CheckpointSequence::new catches the cross-checkpoint decrease.
        let result = CheckpointSequence::new(test_exec_id(), checkpoints);
        assert!(matches!(result, Err(VCPError::EntropyNotMonotonic)));
    }

    #[test]
    fn sequence_leaf_commitments() {
        let checkpoints = vec![
            make_checkpoint(0, 100, 100),
            make_checkpoint(1, 200, 100),
        ];
        let seq = CheckpointSequence::new(test_exec_id(), checkpoints).unwrap();
        let leaves = seq.leaf_commitments();
        assert_eq!(leaves.len(), 2);
        assert_ne!(leaves[0], leaves[1]);
    }

    #[test]
    fn sequence_single_checkpoint() {
        let checkpoints = vec![make_checkpoint(0, 100, 100)];
        let seq = CheckpointSequence::new(test_exec_id(), checkpoints).unwrap();
        assert_eq!(seq.len(), 1);
        assert!(!seq.is_empty());
    }

    #[test]
    fn sequence_rejects_mismatched_execution_id() {
        let other_exec = ExecutionId::new([2u8; 32]).unwrap();
        let cp = Checkpoint::new(
            test_ckpt_id(1),
            other_exec,  // Different execution ID.
            0,
            100,
            100,
            [0; 32],
        ).unwrap();
        let result = CheckpointSequence::new(test_exec_id(), vec![cp]);
        assert!(result.is_err());
    }
}
