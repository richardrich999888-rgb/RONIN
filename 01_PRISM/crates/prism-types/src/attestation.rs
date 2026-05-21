//! Content attestation types for PRISM MPCV mechanism.
//!
//! A ContentAttestation is the final output of an MPCV verification round:
//! a BFT-verified verdict on content authenticity backed by 2f+1 verifier signatures.

use crate::crypto::{DilithiumSignature, Hash256, VrfProof};
use crate::verifier::{AttestationEvidence, AttestationType, VerifierId};

/// Signature from a single verifier on an attestation.
#[derive(Clone, Debug, PartialEq)]
pub struct VerifierSig {
    /// The verifier who signed
    pub verifier_id: VerifierId,
    /// Their Dilithium-3 signature
    pub signature: DilithiumSignature,
}

/// Content Attestation — the BFT-verified verdict on content authenticity.
///
/// This is the primary output of the MPCV protocol. Valid when:
/// 1. verifier_signatures.len() >= 2f+1
/// 2. All signatures are valid Dilithium-3
/// 3. All VRF proofs verify (committee was correctly selected)
/// 4. Majority agreement on attestation_type
/// 5. Content hash matches submitted content
#[derive(Clone, Debug, PartialEq)]
pub struct ContentAttestation {
    /// SHA3-256 hash of the verified content
    pub content_hash: Hash256,
    /// The final verdict (majority vote of 2f+1 committee members)
    pub attestation_type: AttestationType,
    /// Aggregate confidence (weighted average across verifiers)
    pub confidence: f64,
    /// Signatures from committee members (at least 2f+1)
    pub verifier_signatures: Vec<VerifierSig>,
    /// Merkle root of the VRF-selected committee
    pub committee_root: Hash256,
    /// VRF proofs for committee selection
    pub vrf_proofs: Vec<VrfProof>,
    /// Timestamp when attestation was produced (milliseconds since epoch)
    pub timestamp: u64,
    /// Per-verifier evidence summaries
    pub evidence: AttestationEvidence,
    /// Master Dilithium-3 signature over the entire attestation
    pub master_signature: DilithiumSignature,
}

impl ContentAttestation {
    /// Serializes the attestation to canonical bytes for the master signature.
    ///
    /// Includes all fields EXCEPT master_signature itself.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();

        // Content hash
        buf.extend_from_slice(&self.content_hash);

        // Attestation type
        buf.push(self.attestation_type.type_tag());

        // Confidence
        buf.extend_from_slice(&self.confidence.to_be_bytes());

        // Verifier signatures count
        buf.extend_from_slice(&(self.verifier_signatures.len() as u32).to_be_bytes());
        for vs in &self.verifier_signatures {
            buf.extend_from_slice(&(vs.verifier_id.0.len() as u32).to_be_bytes());
            buf.extend_from_slice(&vs.verifier_id.0);
            buf.extend_from_slice(&(vs.signature.0.len() as u32).to_be_bytes());
            buf.extend_from_slice(&vs.signature.0);
        }

        // Committee root
        buf.extend_from_slice(&self.committee_root);

        // VRF proofs count + each proof
        buf.extend_from_slice(&(self.vrf_proofs.len() as u32).to_be_bytes());
        for proof in &self.vrf_proofs {
            buf.extend_from_slice(&(proof.0.len() as u32).to_be_bytes());
            buf.extend_from_slice(&proof.0);
        }

        // Timestamp
        buf.extend_from_slice(&self.timestamp.to_be_bytes());

        // Evidence: summarize as vote counts for determinism
        buf.extend_from_slice(&(self.evidence.authentic_count as u32).to_be_bytes());
        buf.extend_from_slice(&(self.evidence.synthetic_count as u32).to_be_bytes());
        buf.extend_from_slice(&(self.evidence.manipulated_count as u32).to_be_bytes());
        buf.extend_from_slice(&(self.evidence.uncertain_count as u32).to_be_bytes());

        buf
    }
}

/// Errors that can occur during MPCV attestation generation or verification.
#[derive(Clone, Debug, PartialEq)]
pub enum MPCVError {
    /// Not enough votes for quorum
    InsufficientVotes { have: usize, need: usize },
    /// A vote has an invalid signature
    InvalidVoteSignature(VerifierId),
    /// Votes reference different content hashes
    ContentHashMismatch,
    /// A voter is not a member of the committee
    NotCommitteeMember(VerifierId),
    /// Duplicate vote from the same verifier
    DuplicateVote(VerifierId),
    /// VRF proof is invalid for a committee member
    InvalidVrfProof(VerifierId),
    /// Detection service unavailable
    DetectionUnavailable(String),
    /// Signing operation failed
    SigningFailed(String),
}
