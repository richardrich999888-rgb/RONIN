//! Proof verification engine.
//!
//! Verifies cognition proofs by checking Ed25519 signatures,
//! recomputing trace hashes and Merkle roots.

use crate::proof::{recompute_merkle_root, CognitionProof};
use crate::trace::{compute_trace_hash, ExecutionTrace};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Serialize, Deserialize};
use vcp_types::errors::VCPError;

/// Result of verifying a cognition proof against a trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    /// Whether the Ed25519 signature is valid.
    pub signature_valid: bool,
    /// Whether the Merkle root matches the recomputed root.
    pub merkle_valid: bool,
    /// Whether the trace hash matches the proof's trace hash.
    pub trace_hash_valid: bool,
    /// Overall verification result (all checks must pass).
    pub overall: bool,
}

/// Verifies an execution trace against a cognition proof.
///
/// Performs three independent checks:
/// 1. Ed25519 signature verification
/// 2. Trace hash recomputation and comparison
/// 3. Merkle root recomputation and comparison
///
/// All three must pass for `overall` to be `true`.
///
/// # Arguments
///
/// * `trace` — The execution trace to verify.
/// * `proof` — The cognition proof to verify against.
///
/// # Returns
///
/// A `VerificationResult` with individual and overall results.
pub fn verify_trace(
    trace: &ExecutionTrace,
    proof: &CognitionProof,
) -> Result<VerificationResult, VCPError> {
    // 1. Verify Ed25519 signature.
    let signature_valid = verify_signature(proof);

    // 2. Verify trace hash.
    let computed_hash = compute_trace_hash(trace);
    let trace_hash_valid = computed_hash == proof.trace_hash;

    // 3. Verify Merkle root.
    let merkle_valid = match recompute_merkle_root(trace) {
        Ok(root) => root == proof.merkle_root,
        Err(_) => false,
    };

    let overall = signature_valid && trace_hash_valid && merkle_valid;

    Ok(VerificationResult {
        signature_valid,
        merkle_valid,
        trace_hash_valid,
        overall,
    })
}

/// Verifies the Ed25519 signature in a cognition proof.
fn verify_signature(proof: &CognitionProof) -> bool {
    // Reconstruct the signed payload.
    let mut payload = Vec::with_capacity(64);
    payload.extend_from_slice(&proof.trace_hash);
    payload.extend_from_slice(&proof.merkle_root);

    // Parse the public key.
    let pk_bytes: [u8; 32] = match proof.public_key.as_slice().try_into() {
        Ok(b) => b,
        Err(_) => return false,
    };
    let verifying_key = match VerifyingKey::from_bytes(&pk_bytes) {
        Ok(k) => k,
        Err(_) => return false,
    };

    // Parse the signature.
    let sig_bytes: [u8; 64] = match proof.signature.as_slice().try_into() {
        Ok(b) => b,
        Err(_) => return false,
    };
    let signature = Signature::from_bytes(&sig_bytes);

    // Verify.
    verifying_key.verify(&payload, &signature).is_ok()
}
