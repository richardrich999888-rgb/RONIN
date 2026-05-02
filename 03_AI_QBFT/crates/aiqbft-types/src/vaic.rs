//! Verifiable AI Influence Certificate (VAIC) types.
//!
//! A VAIC is a per-round cryptographic certificate proving the entropy constraint
//! was satisfied during leader selection. It is included in every block header (RULE 4).
//!
//! Contains: committee Merkle root, reputation Merkle root, all VRF proofs,
//! effective ALPHA, computed entropy, Dilithium-3 signature.
//!
//! Invalid VAIC = block rejected. No exceptions.

use crate::crypto::{DilithiumSignature, Hash256, VrfProof};
use crate::mode::ConsensusMode;
use crate::validator::ValidatorId;

/// Cryptographic Zero-Knowledge Proof (Groth16 SNARK) establishing human biometric presence.
#[derive(Clone, Debug, PartialEq)]
pub struct ZeroKnowledgeBiometricProof {
    pub proof_a: Vec<u8>,
    pub proof_b: Vec<u8>,
    pub proof_c: Vec<u8>,
    pub public_timestamp: u64,
    pub public_entropy_hash: Hash256,
}

/// Verifiable AI Influence Certificate.
///
/// Every block includes one. In SAFE mode, `alpha_effective` is 0.0
/// and `entropy_computed` equals the maximum for the committee size.
#[derive(Clone, Debug, PartialEq)]
pub struct VerifiableAIInfluenceCertificate {
    /// Consensus round this certificate covers.
    pub round: u64,
    /// View number within the round (increases on view change).
    pub view: u64,
    /// Epoch number (reputation scores are epoch-committed).
    pub epoch: u64,
    /// Merkle root of committee member IDs in canonical order.
    pub committee_root: Hash256,
    /// Merkle root of reputation scores committed at epoch start.
    pub reputation_root: Hash256,
    /// VRF proofs, one per committee member, in committee order.
    pub vrf_proofs: Vec<VrfProof>,
    /// Effective ALPHA used for this round's leader selection.
    /// May be less than configured ALPHA if EBAI reduced it to satisfy entropy floor.
    pub alpha_effective: f64,
    /// Shannon entropy of the leader probability distribution.
    pub entropy_computed: f64,
    /// Minimum entropy required for this committee size: H_max - h_min_delta.
    pub entropy_minimum: f64,
    /// Index of the selected leader in the committee's canonical ordering.
    pub leader_index: u32,
    /// Consensus mode at time of certificate generation.
    pub mode: ConsensusMode,
    /// Zero-Knowledge Proof of human biometric presence.
    pub zkp_bio_proof: ZeroKnowledgeBiometricProof,
    /// Dilithium-3 signature over all above fields, by the leader.
    pub signature: DilithiumSignature,
    /// ValidatorId of the signer (the leader).
    pub signer: ValidatorId,
}

impl VerifiableAIInfluenceCertificate {
    /// Produce the canonical byte representation of all signable fields.
    /// This is what gets signed by Dilithium-3 and what verifiers reconstruct.
    ///
    /// Field order: round || view || epoch || committee_root || reputation_root ||
    /// vrf_proofs (length-prefixed) || alpha_effective (IEEE 754) ||
    /// entropy_computed || entropy_minimum || leader_index || mode.
    pub fn signable_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(&self.round.to_be_bytes());
        buf.extend_from_slice(&self.view.to_be_bytes());
        buf.extend_from_slice(&self.epoch.to_be_bytes());
        buf.extend_from_slice(&self.committee_root);
        buf.extend_from_slice(&self.reputation_root);

        // VRF proofs: encode count then each proof length-prefixed
        buf.extend_from_slice(&(self.vrf_proofs.len() as u32).to_be_bytes());
        for proof in &self.vrf_proofs {
            buf.extend_from_slice(&(proof.0.len() as u32).to_be_bytes());
            buf.extend_from_slice(&proof.0);
        }

        buf.extend_from_slice(&self.alpha_effective.to_be_bytes());
        buf.extend_from_slice(&self.entropy_computed.to_be_bytes());
        buf.extend_from_slice(&self.entropy_minimum.to_be_bytes());
        buf.extend_from_slice(&self.leader_index.to_be_bytes());

        // Mode: 0 = AiAugmented, 1 = Safe
        let mode_byte = match self.mode {
            ConsensusMode::AiAugmented => 0u8,
            ConsensusMode::Safe => 1u8,
        };
        buf.push(mode_byte);

        // ZKP bio proof
        buf.extend_from_slice(&(self.zkp_bio_proof.proof_a.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.zkp_bio_proof.proof_a);
        buf.extend_from_slice(&(self.zkp_bio_proof.proof_b.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.zkp_bio_proof.proof_b);
        buf.extend_from_slice(&(self.zkp_bio_proof.proof_c.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.zkp_bio_proof.proof_c);
        buf.extend_from_slice(&self.zkp_bio_proof.public_timestamp.to_be_bytes());
        buf.extend_from_slice(&self.zkp_bio_proof.public_entropy_hash);

        buf
    }
}

/// Errors that can occur during VAIC verification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VAICError {
    /// Certificate epoch does not match the expected epoch state.
    EpochMismatch,
    /// The reputation Merkle root doesn't match the epoch-committed root.
    ReputationRootMismatch,
    /// A VRF proof failed verification. Contains the index of the invalid proof.
    InvalidVrfProof(usize),
    /// Recomputed entropy doesn't match the certificate's claimed entropy.
    EntropyMismatch,
    /// Entropy is below the minimum allowed threshold.
    EntropyBelowMinimum,
    /// The leader index doesn't match the argmax of the computed weights.
    WrongLeader,
    /// The signer field is not bound to the elected leader.
    SignerMismatch,
    /// The Dilithium-3 signature on the certificate is invalid.
    InvalidSignature,
    /// Committee root doesn't match the expected committee.
    CommitteeRootMismatch,
    /// Alpha effective is negative or exceeds configured maximum.
    InvalidAlpha,
    /// Mode field doesn't match the expected consensus mode.
    ModeMismatch,
    /// The biometric ZKP is missing, backdated past the valid epoch window, or cryptographically invalid.
    InvalidBiometricZKP,
}
