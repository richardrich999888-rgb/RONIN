//! Execution trace capture module.
//!
//! Captures real execution into a structured, hashable trace format.
//! Every step records its input hash, output hash, state hash, and timestamp.

use sha2::{Digest, Sha256};
use serde::{Serialize, Deserialize};
use vcp_commitment::domain_sha256::commit_sha256;
use vcp_types::errors::VCPError;

/// A single captured execution step.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutionStep {
    /// Zero-based index of this step in the trace.
    pub step_index: usize,
    /// Human-readable operation name (e.g., "matrix_multiply", "token_predict").
    pub operation: String,
    /// Domain-separated hash of the step's input data.
    pub input_hash: [u8; 32],
    /// Domain-separated hash of the step's output data.
    pub output_hash: [u8; 32],
    /// Hash of the cumulative state after this step.
    pub state_hash: [u8; 32],
    /// Monotonic nanosecond timestamp.
    pub timestamp_ns: u64,
}

/// Data provided to record a single step of execution.
#[derive(Debug, Clone)]
pub struct StepCapture {
    /// Human-readable operation name.
    pub operation: String,
    /// Raw input bytes for this step.
    pub input_data: Vec<u8>,
    /// Raw output bytes produced by this step.
    pub output_data: Vec<u8>,
    /// Raw state bytes after this step.
    pub state_data: Vec<u8>,
}

/// A complete execution trace suitable for replay and proof generation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutionTrace {
    /// Unique identifier derived from the trace content.
    pub trace_id: [u8; 32],
    /// Deterministic seed used for this execution.
    pub seed: u64,
    /// Domain-separated hash of the original input.
    pub input_hash: [u8; 32],
    /// Domain-separated hash of the final output.
    pub output_hash: [u8; 32],
    /// Ordered list of execution steps.
    pub steps: Vec<ExecutionStep>,
    /// Timestamp when the trace was created (nanoseconds since epoch).
    pub created_at: u64,
}

/// Records a real execution into a structured trace.
///
/// # Arguments
///
/// * `input` — Raw input bytes that initiated the execution.
/// * `seed` — Deterministic seed used for this execution.
/// * `captures` — Step-by-step captures of the execution.
///
/// # Errors
///
/// Returns `VCPError::TraceEmpty` if `captures` is empty.
pub fn record_execution(
    input: &[u8],
    seed: u64,
    captures: Vec<StepCapture>,
) -> Result<ExecutionTrace, VCPError> {
    if captures.is_empty() {
        return Err(VCPError::TraceEmpty);
    }

    let input_hash = commit_sha256("input", input)?;

    let mut steps = Vec::with_capacity(captures.len());
    let mut timestamp_ns = seed; // Use seed as initial timestamp base for determinism.

    for (i, cap) in captures.into_iter().enumerate() {
        let step_input_hash = commit_sha256("step", &cap.input_data)?;
        let step_output_hash = commit_sha256("step", &cap.output_data)?;
        let state_hash = commit_sha256("step", &cap.state_data)?;

        // Deterministic timestamp: seed + step index * fixed interval.
        timestamp_ns = timestamp_ns.saturating_add(1_000_000); // +1ms per step

        steps.push(ExecutionStep {
            step_index: i,
            operation: cap.operation,
            input_hash: step_input_hash,
            output_hash: step_output_hash,
            state_hash,
            timestamp_ns,
        });
    }

    // Final output hash is the last step's output hash.
    let output_hash = steps.last().unwrap().output_hash;

    // Trace ID is the SHA-256 of all step output hashes concatenated (deterministic).
    let trace_id = compute_trace_id(&steps);

    let created_at = steps.last().unwrap().timestamp_ns;

    Ok(ExecutionTrace {
        trace_id,
        seed,
        input_hash,
        output_hash,
        steps,
        created_at,
    })
}

/// Computes the trace ID as SHA-256 of all step output hashes concatenated.
pub fn compute_trace_id(steps: &[ExecutionStep]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-TRACE-ID/");
    for step in steps {
        hasher.update(step.output_hash);
    }
    let result = hasher.finalize();
    let mut id = [0u8; 32];
    id.copy_from_slice(&result);
    id
}

/// Computes the hash over the entire trace content for proof binding.
pub fn compute_trace_hash(trace: &ExecutionTrace) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-TRACE-HASH/");
    hasher.update(trace.trace_id);
    hasher.update(trace.seed.to_le_bytes());
    hasher.update(trace.input_hash);
    hasher.update(trace.output_hash);
    for step in &trace.steps {
        hasher.update(step.step_index.to_le_bytes());
        hasher.update(step.input_hash);
        hasher.update(step.output_hash);
        hasher.update(step.state_hash);
        hasher.update(step.timestamp_ns.to_le_bytes());
    }
    let result = hasher.finalize();
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&result);
    hash
}
