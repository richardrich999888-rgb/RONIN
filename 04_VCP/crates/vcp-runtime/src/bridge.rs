//! Concrete integration bridges for PRISM, AI-QBFT, and AIP.
//!
//! These bridges produce self-contained data structures that can be
//! consumed by the external PRISM, AI-QBFT, and AIP subsystems.
//! They implement the traits defined in `hooks.rs`.

use crate::hooks::{ConsensusSubmitter, IdentityBinder, PrismAttacher};
use crate::proof::CognitionProof;
use crate::trace::ExecutionTrace;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

// ═══════════════════════════════════════════════════════════════════════════
// PRISM Integration — VCP Cognition Assertion for C2PA manifests
// ═══════════════════════════════════════════════════════════════════════════

/// C2PA assertion label for VCP cognition proofs.
pub const VCP_ASSERTION_LABEL: &str = "prism.vcp.v1";

/// A VCP cognition proof formatted as a PRISM-compatible C2PA assertion.
///
/// This assertion type can be embedded in C2PA manifests alongside
/// existing PRISM assertions (EACD, MPCV, AMIS, CPC, PQC).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VcpCognitionAssertionV1 {
    /// Assertion label for C2PA manifest embedding.
    pub label: String,
    /// SHA-256 hash of the content this proof covers (hex).
    pub content_hash_hex: String,
    /// VCP trace ID (hex).
    pub trace_id_hex: String,
    /// SHA-256 hash of the full execution trace (hex).
    pub trace_hash_hex: String,
    /// Merkle root over all step output hashes (hex).
    pub merkle_root_hex: String,
    /// Number of execution steps in the trace.
    pub step_count: usize,
    /// Ed25519 signature over `trace_hash || merkle_root` (hex).
    pub signature_hex: String,
    /// Ed25519 public key of the signer (hex).
    pub public_key_hex: String,
    /// Timestamp when the proof was generated (ms since epoch).
    pub generated_at_ms: u64,
    /// VCP protocol version.
    pub vcp_version: String,
}

/// Bridge that attaches VCP cognition proofs to PRISM C2PA manifests.
#[derive(Debug, Clone)]
pub struct PrismBridge;

impl PrismBridge {
    /// Creates a new PRISM bridge instance.
    pub fn new() -> Self {
        Self
    }

    /// Converts a cognition proof into a C2PA-compatible assertion.
    pub fn to_assertion(
        &self,
        content_hash: &[u8; 32],
        proof: &CognitionProof,
    ) -> VcpCognitionAssertionV1 {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        VcpCognitionAssertionV1 {
            label: VCP_ASSERTION_LABEL.to_string(),
            content_hash_hex: hex_encode(content_hash),
            trace_id_hex: hex_encode(&proof.trace_id),
            trace_hash_hex: hex_encode(&proof.trace_hash),
            merkle_root_hex: hex_encode(&proof.merkle_root),
            step_count: proof.step_count,
            signature_hex: hex_encode(&proof.signature),
            public_key_hex: hex_encode(&proof.public_key),
            generated_at_ms: now_ms,
            vcp_version: "0.2.0".to_string(),
        }
    }
}

impl PrismAttacher for PrismBridge {
    type Error = String;

    fn attach_proof(
        &self,
        content_hash: &[u8; 32],
        proof: &CognitionProof,
    ) -> Result<(), Self::Error> {
        let assertion = self.to_assertion(content_hash, proof);
        // Validate the assertion is well-formed before "attaching".
        if assertion.trace_id_hex.len() != 64 {
            return Err("invalid trace_id length".to_string());
        }
        if assertion.signature_hex.len() != 128 {
            return Err("invalid signature length".to_string());
        }
        if assertion.public_key_hex.len() != 64 {
            return Err("invalid public_key length".to_string());
        }
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// AI-QBFT Integration — Consensus Proposal for BFT quorum
// ═══════════════════════════════════════════════════════════════════════════

/// A cognition proof packaged as a BFT consensus proposal.
///
/// AI-QBFT nodes vote on whether the cognition proof is valid,
/// using the EBAI (Entropy-Bounded AI Influence) mechanism to ensure
/// no single AI agent can dominate the consensus outcome.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConsensusProposal {
    /// Unique proposal ID derived from the trace ID.
    pub proposal_id: [u8; 32],
    /// The cognition proof being proposed for consensus.
    pub trace_hash: [u8; 32],
    /// Merkle root for quick verification by consensus nodes.
    pub merkle_root: [u8; 32],
    /// Number of steps (consensus nodes use this for resource estimation).
    pub step_count: usize,
    /// Public key of the original prover.
    pub prover_key: Vec<u8>,
    /// Signature for proposal authentication.
    pub prover_signature: Vec<u8>,
    /// Round number for BFT consensus sequencing.
    pub round: u64,
    /// Required quorum fraction (e.g., 2/3 + 1 of validators).
    pub quorum_threshold: u32,
}

/// Bridge that submits VCP cognition proofs to AI-QBFT consensus.
#[derive(Debug, Clone)]
pub struct AiqbftBridge {
    /// Current consensus round number.
    round: u64,
    /// Quorum threshold (default: 67 = 2/3).
    quorum_threshold: u32,
}

impl AiqbftBridge {
    /// Creates a new AI-QBFT bridge with default settings.
    pub fn new() -> Self {
        Self {
            round: 0,
            quorum_threshold: 67, // 2/3 + 1
        }
    }

    /// Creates a new AI-QBFT bridge with a specific round and threshold.
    pub fn with_config(round: u64, quorum_threshold: u32) -> Self {
        Self {
            round,
            quorum_threshold,
        }
    }

    /// Converts a cognition proof into a consensus proposal.
    pub fn to_proposal(&self, proof: &CognitionProof) -> ConsensusProposal {
        // Proposal ID = SHA-256("VCP-PROPOSAL/" || trace_id || round)
        let mut hasher = Sha256::new();
        hasher.update(b"VCP-PROPOSAL/");
        hasher.update(proof.trace_id);
        hasher.update(self.round.to_le_bytes());
        let result = hasher.finalize();
        let mut proposal_id = [0u8; 32];
        proposal_id.copy_from_slice(&result);

        ConsensusProposal {
            proposal_id,
            trace_hash: proof.trace_hash,
            merkle_root: proof.merkle_root,
            step_count: proof.step_count,
            prover_key: proof.public_key.clone(),
            prover_signature: proof.signature.clone(),
            round: self.round,
            quorum_threshold: self.quorum_threshold,
        }
    }
}

impl ConsensusSubmitter for AiqbftBridge {
    type Error = String;

    fn submit_for_consensus(&self, proof: &CognitionProof) -> Result<bool, Self::Error> {
        let proposal = self.to_proposal(proof);
        // Validate proposal is well-formed.
        if proposal.prover_key.len() != 32 {
            return Err("invalid prover key length".to_string());
        }
        if proposal.prover_signature.len() != 64 {
            return Err("invalid signature length".to_string());
        }
        if proposal.step_count == 0 {
            return Err("empty trace cannot be submitted".to_string());
        }
        // In production, this broadcasts to BFT nodes and awaits quorum.
        // For now, return success if the proposal is well-formed.
        Ok(true)
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// AIP Integration — Cognition Binding to Agent Identity
// ═══════════════════════════════════════════════════════════════════════════

/// A cognition proof bound to an AIP agent identity.
///
/// This creates an auditable link between an AI agent's identity
/// (as defined by the Agent Identity Protocol) and the specific
/// cognition trace that produced some output.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CognitionBinding {
    /// AIP agent ID this cognition is bound to.
    pub agent_id: String,
    /// SHA-256 hash of the agent ID + trace ID (binding commitment).
    pub binding_hash: [u8; 32],
    /// The trace ID of the cognition proof.
    pub trace_id: [u8; 32],
    /// The trace hash for quick verification.
    pub trace_hash: [u8; 32],
    /// Number of execution steps (for audit purposes).
    pub step_count: usize,
    /// Ed25519 public key that signed the proof.
    pub prover_key: Vec<u8>,
    /// Timestamp of binding creation (ms since epoch).
    pub bound_at_ms: u64,
}

/// Bridge that binds VCP cognition proofs to AIP agent identities.
#[derive(Debug, Clone)]
pub struct AipBridge;

impl AipBridge {
    /// Creates a new AIP bridge.
    pub fn new() -> Self {
        Self
    }

    /// Creates a cognition binding between an agent and a trace.
    pub fn create_binding(
        &self,
        agent_id: &str,
        trace: &ExecutionTrace,
        proof: &CognitionProof,
    ) -> CognitionBinding {
        // Binding hash = SHA-256("VCP-BINDING/" || agent_id || trace_id)
        let mut hasher = Sha256::new();
        hasher.update(b"VCP-BINDING/");
        hasher.update(agent_id.as_bytes());
        hasher.update(trace.trace_id);
        let result = hasher.finalize();
        let mut binding_hash = [0u8; 32];
        binding_hash.copy_from_slice(&result);

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        CognitionBinding {
            agent_id: agent_id.to_string(),
            binding_hash,
            trace_id: trace.trace_id,
            trace_hash: proof.trace_hash,
            step_count: trace.steps.len(),
            prover_key: proof.public_key.clone(),
            bound_at_ms: now_ms,
        }
    }

    /// Verifies a cognition binding is consistent.
    pub fn verify_binding(
        &self,
        binding: &CognitionBinding,
        trace: &ExecutionTrace,
    ) -> bool {
        // Recompute binding hash.
        let mut hasher = Sha256::new();
        hasher.update(b"VCP-BINDING/");
        hasher.update(binding.agent_id.as_bytes());
        hasher.update(trace.trace_id);
        let result = hasher.finalize();
        let mut expected = [0u8; 32];
        expected.copy_from_slice(&result);

        binding.binding_hash == expected
            && binding.trace_id == trace.trace_id
            && binding.step_count == trace.steps.len()
    }
}

impl IdentityBinder for AipBridge {
    type Error = String;

    fn bind_to_agent(
        &self,
        agent_id: &str,
        trace: &ExecutionTrace,
        proof: &CognitionProof,
    ) -> Result<(), Self::Error> {
        if agent_id.is_empty() {
            return Err("agent_id cannot be empty".to_string());
        }
        let binding = self.create_binding(agent_id, trace, proof);
        // Verify the binding is self-consistent.
        if !self.verify_binding(&binding, trace) {
            return Err("binding verification failed".to_string());
        }
        Ok(())
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Utility
// ═══════════════════════════════════════════════════════════════════════════

/// Hex-encodes a byte slice.
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
