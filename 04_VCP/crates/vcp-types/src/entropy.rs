//! Entropy types for execution verification.
//!
//! Entropy serves as a thermodynamic witness of computation in the VCP protocol.
//! The second law of thermodynamics guarantees that entropy is non-decreasing
//! in any real computation, providing an unforgeable physical signature.
//!
//! ## Physical Invariant
//!
//! Cumulative entropy at checkpoint C_j must be ≥ cumulative entropy at C_i
//! for all j > i. Any decrease indicates fabricated checkpoints.

use crate::errors::VCPError;
use core::fmt;

/// A cryptographic receipt binding an entropy measurement to its source.
///
/// Ties a specific entropy value (in discrete units) to a checkpoint
/// and agent, preventing entropy values from being reused or transplanted.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntropyReceipt {
    /// Cumulative entropy at this point, in discrete units (1 unit = k_B × ln(2)).
    cumulative_entropy: u64,
    /// Entropy delta since the previous checkpoint.
    delta_entropy: u64,
    /// Step number (checkpoint index) this receipt corresponds to.
    step: u64,
    /// SHA-256 commitment binding this entropy to the checkpoint data.
    commitment: [u8; 32],
}

impl EntropyReceipt {
    /// Creates a new entropy receipt.
    ///
    /// # Arguments
    ///
    /// * `cumulative_entropy` — Total entropy from execution start to this step.
    /// * `delta_entropy` — Entropy produced since the previous step.
    /// * `step` — Zero-indexed step number.
    /// * `commitment` — SHA-256 commitment over the entropy measurement data.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::CanonicalOverflow` if `cumulative_entropy < delta_entropy`
    /// (which would imply negative prior entropy — physically impossible).
    pub fn new(
        cumulative_entropy: u64,
        delta_entropy: u64,
        step: u64,
        commitment: [u8; 32],
    ) -> Result<Self, VCPError> {
        if step > 0 && cumulative_entropy < delta_entropy {
            return Err(VCPError::CanonicalOverflow {
                description: format!(
                    "cumulative entropy {cumulative_entropy} < delta {delta_entropy} at step {step}"
                ),
            });
        }
        Ok(Self {
            cumulative_entropy,
            delta_entropy,
            step,
            commitment,
        })
    }

    /// Returns the cumulative entropy at this step.
    pub fn cumulative_entropy(&self) -> u64 {
        self.cumulative_entropy
    }

    /// Returns the entropy delta since the previous step.
    pub fn delta_entropy(&self) -> u64 {
        self.delta_entropy
    }

    /// Returns the step number.
    pub fn step(&self) -> u64 {
        self.step
    }

    /// Returns the binding commitment.
    pub fn commitment(&self) -> &[u8; 32] {
        &self.commitment
    }
}

/// Aggregate entropy profile for an entire execution.
///
/// Summarizes the entropy characteristics of an execution for efficient
/// verification without replaying all checkpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EntropyProfile {
    /// Total entropy produced across all checkpoints.
    total_entropy: u64,
    /// Number of checkpoints in the execution.
    checkpoint_count: u32,
    /// Minimum per-step entropy delta observed.
    min_delta: u64,
    /// Maximum per-step entropy delta observed.
    max_delta: u64,
    /// Whether entropy is strictly monotonically non-decreasing.
    monotonic: bool,
}

impl EntropyProfile {
    /// Creates a new entropy profile from execution statistics.
    ///
    /// # Arguments
    ///
    /// * `total_entropy` — Sum of all entropy deltas.
    /// * `checkpoint_count` — Number of checkpoints (must be > 0).
    /// * `min_delta` — Smallest per-step delta.
    /// * `max_delta` — Largest per-step delta.
    /// * `monotonic` — Whether the cumulative sequence was non-decreasing.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::EmptyInput` if `checkpoint_count` is 0.
    pub fn new(
        total_entropy: u64,
        checkpoint_count: u32,
        min_delta: u64,
        max_delta: u64,
        monotonic: bool,
    ) -> Result<Self, VCPError> {
        if checkpoint_count == 0 {
            return Err(VCPError::EmptyInput {
                operation: "entropy_profile",
            });
        }
        Ok(Self {
            total_entropy,
            checkpoint_count,
            min_delta,
            max_delta,
            monotonic,
        })
    }

    /// Returns the total entropy produced.
    pub fn total_entropy(&self) -> u64 {
        self.total_entropy
    }

    /// Returns the checkpoint count.
    pub fn checkpoint_count(&self) -> u32 {
        self.checkpoint_count
    }

    /// Returns the average entropy per step as a floating-point approximation.
    pub fn average_delta(&self) -> f64 {
        self.total_entropy as f64 / self.checkpoint_count as f64
    }

    /// Returns the minimum per-step delta.
    pub fn min_delta(&self) -> u64 {
        self.min_delta
    }

    /// Returns the maximum per-step delta.
    pub fn max_delta(&self) -> u64 {
        self.max_delta
    }

    /// Returns whether the entropy sequence was monotonically non-decreasing.
    pub fn is_monotonic(&self) -> bool {
        self.monotonic
    }
}

impl fmt::Display for EntropyProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "EntropyProfile(total={}, checkpoints={}, avg={:.1}, monotonic={})",
            self.total_entropy,
            self.checkpoint_count,
            self.average_delta(),
            self.monotonic
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entropy_receipt_valid() {
        let receipt = EntropyReceipt::new(100, 20, 5, [0xAA; 32]).unwrap();
        assert_eq!(receipt.cumulative_entropy(), 100);
        assert_eq!(receipt.delta_entropy(), 20);
        assert_eq!(receipt.step(), 5);
    }

    #[test]
    fn entropy_receipt_step_zero_allows_any_delta() {
        // At step 0, cumulative == delta is fine (first step).
        let receipt = EntropyReceipt::new(50, 50, 0, [0; 32]).unwrap();
        assert_eq!(receipt.cumulative_entropy(), 50);
    }

    #[test]
    fn entropy_receipt_rejects_impossible_delta() {
        // cumulative=10, delta=20 at step 5 → impossible (prior would be -10)
        let result = EntropyReceipt::new(10, 20, 5, [0; 32]);
        assert!(result.is_err());
    }

    #[test]
    fn entropy_receipt_zero_delta_allowed() {
        let receipt = EntropyReceipt::new(100, 0, 10, [0xFF; 32]).unwrap();
        assert_eq!(receipt.delta_entropy(), 0);
    }

    #[test]
    fn entropy_profile_valid() {
        let profile = EntropyProfile::new(1000, 10, 50, 200, true).unwrap();
        assert_eq!(profile.total_entropy(), 1000);
        assert_eq!(profile.checkpoint_count(), 10);
        assert!((profile.average_delta() - 100.0).abs() < 1e-10);
        assert_eq!(profile.min_delta(), 50);
        assert_eq!(profile.max_delta(), 200);
        assert!(profile.is_monotonic());
    }

    #[test]
    fn entropy_profile_rejects_zero_checkpoints() {
        let result = EntropyProfile::new(0, 0, 0, 0, true);
        assert!(result.is_err());
    }

    #[test]
    fn entropy_profile_display() {
        let profile = EntropyProfile::new(1000, 10, 50, 200, true).unwrap();
        let display = format!("{profile}");
        assert!(display.contains("total=1000"));
        assert!(display.contains("checkpoints=10"));
    }

    #[test]
    fn entropy_receipt_equality() {
        let r1 = EntropyReceipt::new(100, 20, 5, [0xAA; 32]).unwrap();
        let r2 = EntropyReceipt::new(100, 20, 5, [0xAA; 32]).unwrap();
        let r3 = EntropyReceipt::new(100, 20, 5, [0xBB; 32]).unwrap();
        assert_eq!(r1, r2);
        assert_ne!(r1, r3);
    }
}
