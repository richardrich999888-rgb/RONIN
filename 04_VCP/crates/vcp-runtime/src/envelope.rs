//! Deterministic execution envelope.
//!
//! Wraps execution with a fixed seed and captures all I/O,
//! guaranteeing: same input + same seed → same trace.

use crate::trace::{record_execution, ExecutionTrace, StepCapture};
use vcp_types::errors::VCPError;

/// Wraps execution in a deterministic envelope.
///
/// The executor function receives the input bytes and seed, and must return
/// a deterministic sequence of step captures. The same input and seed must
/// always produce the same captures.
///
/// # Arguments
///
/// * `input` — Raw input bytes.
/// * `seed` — Deterministic seed controlling all randomness.
/// * `executor` — Function that performs the actual execution.
///
/// # Errors
///
/// Returns `VCPError::TraceEmpty` if the executor produces no steps.
pub fn wrap_execution<F>(
    input: &[u8],
    seed: u64,
    executor: F,
) -> Result<ExecutionTrace, VCPError>
where
    F: FnOnce(&[u8], u64) -> Vec<StepCapture>,
{
    let captures = executor(input, seed);
    record_execution(input, seed, captures)
}
