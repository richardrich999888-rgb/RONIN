//! Cryptographic proof generation for execution traces.
//!
//! Generates Merkle + Ed25519 proofs binding an execution trace
//! to a verifiable cryptographic commitment.

use crate::trace::{compute_trace_hash, ExecutionTrace};
use ed25519_dalek::{Signer, SigningKey};
use serde::{Serialize, Deserialize};
use vcp_checkpoint::merkle::MerkleTree;
use vcp_types::errors::VCPError;

/// A cryptographic proof of cognition over an execution trace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionProof {
    /// The trace ID this proof covers.
    pub trace_id: [u8; 32],
    /// SHA-256 hash of the entire trace content.
    pub trace_hash: [u8; 32],
    /// Merkle root over all step output hashes.
    pub merkle_root: [u8; 32],
    /// Number of steps in the trace.
    pub step_count: usize,
    /// Ed25519 signature over `trace_hash || merkle_root`.
    pub signature: Vec<u8>,
    /// The Ed25519 public key that created this proof.
    pub public_key: Vec<u8>,
}

/// Generates a cryptographic cognition proof for an execution trace.
///
/// # Arguments
///
/// * `trace` — The execution trace to prove.
/// * `signing_key` — Ed25519 signing key for the proof signature.
///
/// # Errors
///
/// Returns `VCPError::TraceEmpty` if the trace has no steps.
/// Returns `VCPError::EmptyInput` if Merkle tree construction fails.
pub fn generate_proof(
    trace: &ExecutionTrace,
    signing_key: &SigningKey,
) -> Result<CognitionProof, VCPError> {
    if trace.steps.is_empty() {
        return Err(VCPError::TraceEmpty);
    }

    // 1. Compute the full trace hash.
    let trace_hash = compute_trace_hash(trace);

    // 2. Build Merkle tree over step output hashes.
    let leaves: Vec<[u8; 32]> = trace.steps.iter().map(|s| s.output_hash).collect();
    let merkle_tree = MerkleTree::build(leaves)?;
    let merkle_root = *merkle_tree.root();

    // 3. Sign trace_hash || merkle_root.
    let mut sign_payload = Vec::with_capacity(64);
    sign_payload.extend_from_slice(&trace_hash);
    sign_payload.extend_from_slice(&merkle_root);

    let signature = signing_key.sign(&sign_payload);
    let public_key = signing_key.verifying_key();

    Ok(CognitionProof {
        trace_id: trace.trace_id,
        trace_hash,
        merkle_root,
        step_count: trace.steps.len(),
        signature: signature.to_bytes().to_vec(),
        public_key: public_key.to_bytes().to_vec(),
    })
}

/// Recomputes the Merkle root from a trace for verification.
pub fn recompute_merkle_root(trace: &ExecutionTrace) -> Result<[u8; 32], VCPError> {
    if trace.steps.is_empty() {
        return Err(VCPError::TraceEmpty);
    }
    let leaves: Vec<[u8; 32]> = trace.steps.iter().map(|s| s.output_hash).collect();
    let tree = MerkleTree::build(leaves)?;
    Ok(*tree.root())
}
