//! Full cognition verification pipeline.
//!
//! Orchestrates the complete flow: capture → replay → prove → verify.

use crate::envelope::wrap_execution;
use crate::proof::{generate_proof, CognitionProof};
use crate::replay::{replay_trace, ReplayResult};
use crate::trace::{ExecutionTrace, StepCapture};
use crate::verify::{verify_trace, VerificationResult};
use ed25519_dalek::SigningKey;
use serde::{Serialize, Deserialize};
use vcp_types::errors::VCPError;

/// Complete result of the cognition verification pipeline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineResult {
    /// The captured execution trace.
    pub trace: ExecutionTrace,
    /// The cryptographic cognition proof.
    pub proof: CognitionProof,
    /// Result of replaying the trace.
    pub replay: ReplayResult,
    /// Result of verifying the proof against the trace.
    pub verification: VerificationResult,
    /// Whether the entire pipeline passed.
    pub verified: bool,
}

/// Runs the full cognition verification pipeline.
///
/// 1. Captures execution into a trace via `wrap_execution`.
/// 2. Replays the trace to confirm determinism.
/// 3. Generates a cryptographic proof (Merkle + Ed25519).
/// 4. Verifies the proof against the trace.
///
/// # Arguments
///
/// * `input` — Raw input bytes.
/// * `seed` — Deterministic seed.
/// * `executor` — Deterministic execution function (called twice: once for capture, once for replay).
/// * `signing_key` — Ed25519 key for proof signing.
///
/// # Errors
///
/// Returns errors if any phase fails.
pub fn verify_cognition<F>(
    input: &[u8],
    seed: u64,
    executor: F,
    signing_key: &SigningKey,
) -> Result<PipelineResult, VCPError>
where
    F: Fn(&[u8], u64) -> Vec<StepCapture>,
{
    // Step 1: Capture execution.
    let trace = wrap_execution(input, seed, |i, s| executor(i, s))?;

    // Step 2: Replay for determinism check.
    let replay = replay_trace(&trace, input, |i, s| executor(i, s))?;

    // Step 3: Generate cryptographic proof.
    let proof = generate_proof(&trace, signing_key)?;

    // Step 4: Verify the proof.
    let verification = verify_trace(&trace, &proof)?;

    let verified = replay.matches && verification.overall;

    Ok(PipelineResult {
        trace,
        proof,
        replay,
        verification,
        verified,
    })
}
