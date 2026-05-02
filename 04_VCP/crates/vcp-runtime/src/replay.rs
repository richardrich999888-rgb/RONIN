//! Replay engine for deterministic trace re-execution.
//!
//! Re-runs an execution using the original seed and input, then
//! compares the result step-by-step against the recorded trace.

use crate::trace::{ExecutionTrace, StepCapture};
use crate::envelope::wrap_execution;
use serde::{Serialize, Deserialize};
use vcp_types::errors::VCPError;

/// Result of replaying an execution trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayResult {
    /// Whether the replayed trace matches the original.
    pub matches: bool,
    /// The step index where divergence was first detected, if any.
    pub divergence_point: Option<usize>,
    /// The trace hash from the original trace.
    pub original_output: [u8; 32],
    /// The trace hash from the replayed trace.
    pub replayed_output: [u8; 32],
}

/// Replays an execution trace using the same seed and input.
///
/// The executor function must be the same deterministic function used
/// during original recording. The replay compares each step's output hash.
///
/// # Arguments
///
/// * `original` — The original execution trace to replay against.
/// * `input` — The original raw input bytes.
/// * `executor` — The same deterministic executor function.
///
/// # Returns
///
/// A `ReplayResult` indicating whether the replay matched.
pub fn replay_trace<F>(
    original: &ExecutionTrace,
    input: &[u8],
    executor: F,
) -> Result<ReplayResult, VCPError>
where
    F: FnOnce(&[u8], u64) -> Vec<StepCapture>,
{
    let replayed = wrap_execution(input, original.seed, executor)?;

    // Compare step by step.
    let divergence_point = find_divergence_point(original, &replayed);
    let matches = divergence_point.is_none()
        && original.output_hash == replayed.output_hash
        && original.steps.len() == replayed.steps.len();

    Ok(ReplayResult {
        matches,
        divergence_point,
        original_output: original.output_hash,
        replayed_output: replayed.output_hash,
    })
}

/// Finds the first step where two traces diverge.
fn find_divergence_point(a: &ExecutionTrace, b: &ExecutionTrace) -> Option<usize> {
    let min_len = a.steps.len().min(b.steps.len());
    for i in 0..min_len {
        if a.steps[i].output_hash != b.steps[i].output_hash {
            return Some(i);
        }
    }
    // Different lengths = divergence at the end of the shorter trace.
    if a.steps.len() != b.steps.len() {
        return Some(min_len);
    }
    None
}
