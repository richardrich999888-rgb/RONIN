//! Integration hooks for PRISM, AI-QBFT, and AIP.
//!
//! These traits define the integration points where cognition proofs
//! connect to the broader KAIRON ecosystem. Implementations are
//! provided by the respective subsystems.

use crate::proof::CognitionProof;
use crate::trace::ExecutionTrace;

/// Attaches a cognition proof to PRISM content provenance.
///
/// Implementors bind the proof to a content attestation certificate,
/// allowing content consumers to verify the cognition behind the content.
pub trait PrismAttacher {
    /// Error type for PRISM attachment failures.
    type Error;

    /// Attaches a cognition proof to a content item.
    ///
    /// # Arguments
    ///
    /// * `content_hash` — SHA-256 hash of the content to attest.
    /// * `proof` — The cognition proof to attach.
    fn attach_proof(
        &self,
        content_hash: &[u8; 32],
        proof: &CognitionProof,
    ) -> Result<(), Self::Error>;
}

/// Submits a cognition proof to AI-QBFT consensus.
///
/// Implementors broadcast the proof to BFT consensus nodes for
/// quorum verification, ensuring Byzantine fault tolerance.
pub trait ConsensusSubmitter {
    /// Error type for consensus submission failures.
    type Error;

    /// Submits a proof for BFT consensus verification.
    ///
    /// # Arguments
    ///
    /// * `proof` — The cognition proof to submit.
    ///
    /// # Returns
    ///
    /// `true` if the BFT quorum accepted the proof, `false` if rejected.
    fn submit_for_consensus(
        &self,
        proof: &CognitionProof,
    ) -> Result<bool, Self::Error>;
}

/// Binds a cognition proof to an AIP agent identity.
///
/// Implementors cryptographically link the proof to the agent's
/// Agent Identity Document (AID), establishing accountability.
pub trait IdentityBinder {
    /// Error type for identity binding failures.
    type Error;

    /// Binds a cognition proof to an agent identity.
    ///
    /// # Arguments
    ///
    /// * `agent_id` — The AIP agent ID to bind to.
    /// * `trace` — The execution trace.
    /// * `proof` — The cognition proof to bind.
    fn bind_to_agent(
        &self,
        agent_id: &str,
        trace: &ExecutionTrace,
        proof: &CognitionProof,
    ) -> Result<(), Self::Error>;
}
