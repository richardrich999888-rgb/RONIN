//! DTOs (Data Transfer Objects) mapping between Core Domain types and Serde JSON.
//!
//! RULE 7 requires `aiqbft-types` to have zero external dependencies, including `serde`.
//! Therefore, we map domain types to DTOs here in the persistence layer.

use aiqbft_types::block::{Block, BlockHeader, Transaction};
use aiqbft_types::consensus::CommitCertificate;
use aiqbft_types::crypto::{DilithiumSignature, VrfProof};
use aiqbft_types::mode::{ConsensusMode, ModeAttestation, ModeTransition, TriggerReason};
use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
use aiqbft_types::validator::ValidatorId;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct BlockDto {
    pub header: BlockHeaderDto,
    pub transactions: Vec<TransactionDto>,
    pub commit_certificate: CommitCertificateDto,
}

impl BlockDto {
    pub fn from_domain(b: &Block) -> Self {
        Self {
            header: BlockHeaderDto::from_domain(&b.header),
            transactions: b
                .transactions
                .iter()
                .map(TransactionDto::from_domain)
                .collect(),
            commit_certificate: CommitCertificateDto::from_domain(&b.commit_certificate),
        }
    }

    pub fn into_domain(self) -> Block {
        Block {
            header: self.header.into_domain(),
            transactions: self
                .transactions
                .into_iter()
                .map(|t| t.into_domain())
                .collect(),
            commit_certificate: self.commit_certificate.into_domain(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct BlockHeaderDto {
    pub height: u64,
    pub round: u64,
    pub view: u64,
    pub parent_hash: [u8; 32],
    pub state_root: [u8; 32],
    pub transactions_root: [u8; 32],
    pub timestamp: u64,
    pub proposer: Vec<u8>,
    pub vaic: VAICDto,
    pub mode: u8,
    pub mode_attestation: Option<ModeAttestationDto>,
}

impl BlockHeaderDto {
    pub fn from_domain(h: &BlockHeader) -> Self {
        Self {
            height: h.height,
            round: h.round,
            view: h.view,
            parent_hash: h.parent_hash,
            state_root: h.state_root,
            transactions_root: h.transactions_root,
            timestamp: h.timestamp,
            proposer: h.proposer.0.clone(),
            vaic: VAICDto::from_domain(&h.vaic),
            mode: match h.mode {
                ConsensusMode::AiAugmented => 0,
                ConsensusMode::Safe => 1,
            },
            mode_attestation: h
                .mode_attestation
                .as_ref()
                .map(ModeAttestationDto::from_domain),
        }
    }

    pub fn into_domain(self) -> BlockHeader {
        BlockHeader {
            height: self.height,
            round: self.round,
            view: self.view,
            parent_hash: self.parent_hash,
            state_root: self.state_root,
            transactions_root: self.transactions_root,
            timestamp: self.timestamp,
            proposer: ValidatorId(self.proposer),
            vaic: self.vaic.into_domain(),
            mode: match self.mode {
                0 => ConsensusMode::AiAugmented,
                _ => ConsensusMode::Safe,
            },
            mode_attestation: self.mode_attestation.map(|m| m.into_domain()),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct TransactionDto {
    pub data: Vec<u8>,
}

impl TransactionDto {
    pub fn from_domain(t: &Transaction) -> Self {
        Self {
            data: t.data.clone(),
        }
    }
    pub fn into_domain(self) -> Transaction {
        Transaction { data: self.data }
    }
}

#[derive(Serialize, Deserialize)]
pub struct CommitCertificateDto {
    pub height: u64,
    pub view: u64,
    pub block_hash: [u8; 32],
    pub commit_signatures: Vec<(Vec<u8>, Vec<u8>)>,
}

impl CommitCertificateDto {
    pub fn from_domain(c: &CommitCertificate) -> Self {
        Self {
            height: c.height,
            view: c.view,
            block_hash: c.block_hash,
            commit_signatures: c
                .commit_signatures
                .iter()
                .map(|(v, s)| (v.0.clone(), s.0.clone()))
                .collect(),
        }
    }
    pub fn into_domain(self) -> CommitCertificate {
        CommitCertificate {
            height: self.height,
            view: self.view,
            block_hash: self.block_hash,
            commit_signatures: self
                .commit_signatures
                .into_iter()
                .map(|(v, s)| (ValidatorId(v), DilithiumSignature(s)))
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct ZeroKnowledgeBiometricProofDto {
    pub proof_a: Vec<u8>,
    pub proof_b: Vec<u8>,
    pub proof_c: Vec<u8>,
    pub public_timestamp: u64,
    pub public_entropy_hash: [u8; 32],
}

impl ZeroKnowledgeBiometricProofDto {
    pub fn from_domain(z: &ZeroKnowledgeBiometricProof) -> Self {
        Self {
            proof_a: z.proof_a.clone(),
            proof_b: z.proof_b.clone(),
            proof_c: z.proof_c.clone(),
            public_timestamp: z.public_timestamp,
            public_entropy_hash: z.public_entropy_hash,
        }
    }
    pub fn into_domain(self) -> ZeroKnowledgeBiometricProof {
        ZeroKnowledgeBiometricProof {
            proof_a: self.proof_a,
            proof_b: self.proof_b,
            proof_c: self.proof_c,
            public_timestamp: self.public_timestamp,
            public_entropy_hash: self.public_entropy_hash,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct VAICDto {
    pub round: u64,
    pub view: u64,
    pub epoch: u64,
    pub committee_root: [u8; 32],
    pub reputation_root: [u8; 32],
    pub vrf_proofs: Vec<Vec<u8>>,
    pub alpha_effective: f64,
    pub entropy_computed: f64,
    pub entropy_minimum: f64,
    pub leader_index: u32,
    pub mode: u8,
    pub zkp_bio_proof: ZeroKnowledgeBiometricProofDto,
    pub signature: Vec<u8>,
    pub signer: Vec<u8>,
}

impl VAICDto {
    pub fn from_domain(v: &VerifiableAIInfluenceCertificate) -> Self {
        Self {
            round: v.round,
            view: v.view,
            epoch: v.epoch,
            committee_root: v.committee_root,
            reputation_root: v.reputation_root,
            vrf_proofs: v.vrf_proofs.iter().map(|p| p.0.clone()).collect(),
            alpha_effective: v.alpha_effective,
            entropy_computed: v.entropy_computed,
            entropy_minimum: v.entropy_minimum,
            leader_index: v.leader_index,
            mode: match v.mode {
                ConsensusMode::AiAugmented => 0,
                ConsensusMode::Safe => 1,
            },
            zkp_bio_proof: ZeroKnowledgeBiometricProofDto::from_domain(&v.zkp_bio_proof),
            signature: v.signature.0.clone(),
            signer: v.signer.0.clone(),
        }
    }

    pub fn into_domain(self) -> VerifiableAIInfluenceCertificate {
        VerifiableAIInfluenceCertificate {
            round: self.round,
            view: self.view,
            epoch: self.epoch,
            committee_root: self.committee_root,
            reputation_root: self.reputation_root,
            vrf_proofs: self.vrf_proofs.into_iter().map(VrfProof).collect(),
            alpha_effective: self.alpha_effective,
            entropy_computed: self.entropy_computed,
            entropy_minimum: self.entropy_minimum,
            leader_index: self.leader_index,
            mode: match self.mode {
                0 => ConsensusMode::AiAugmented,
                _ => ConsensusMode::Safe,
            },
            zkp_bio_proof: self.zkp_bio_proof.into_domain(),
            signature: DilithiumSignature(self.signature),
            signer: ValidatorId(self.signer),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct ModeAttestationDto {
    pub transition: ModeTransitionDto,
    pub evidence: Vec<u8>,
    pub evidence_hash: [u8; 32],
    pub attestation_signatures: Vec<AttestationVoteDto>,
}

#[derive(Serialize, Deserialize)]
pub struct AttestationVoteDto {
    pub validator_id: Vec<u8>,
    pub signature: Vec<u8>,
}

impl AttestationVoteDto {
    pub fn from_domain(v: &aiqbft_types::mode::AttestationVote) -> Self {
        Self {
            validator_id: v.validator_id.0.clone(),
            signature: v.signature.0.clone(),
        }
    }
    pub fn into_domain(self) -> aiqbft_types::mode::AttestationVote {
        aiqbft_types::mode::AttestationVote {
            validator_id: ValidatorId(self.validator_id),
            signature: DilithiumSignature(self.signature),
        }
    }
}

impl ModeAttestationDto {
    pub fn from_domain(m: &ModeAttestation) -> Self {
        Self {
            transition: ModeTransitionDto::from_domain(&m.transition),
            evidence: m.evidence.clone(),
            evidence_hash: m.evidence_hash,
            attestation_signatures: m
                .attestation_signatures
                .iter()
                .map(AttestationVoteDto::from_domain)
                .collect(),
        }
    }

    pub fn into_domain(self) -> ModeAttestation {
        ModeAttestation {
            transition: self.transition.into_domain(),
            evidence: self.evidence,
            evidence_hash: self.evidence_hash,
            attestation_signatures: self
                .attestation_signatures
                .into_iter()
                .map(|v| v.into_domain())
                .collect(),
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct ModeTransitionDto {
    pub direction: u8,
    pub from_mode: u8,
    pub to_mode: u8,
    pub reason: String,
    pub height: u64,
    pub epoch: u64,
}

impl ModeTransitionDto {
    pub fn from_domain(m: &ModeTransition) -> Self {
        Self {
            direction: match m.direction {
                aiqbft_types::mode::TransitionDirection::Degradation => 0,
                aiqbft_types::mode::TransitionDirection::Recovery => 1,
            },
            from_mode: match m.from_mode {
                ConsensusMode::AiAugmented => 0,
                ConsensusMode::Safe => 1,
            },
            to_mode: match m.to_mode {
                ConsensusMode::AiAugmented => 0,
                ConsensusMode::Safe => 1,
            },
            reason: match &m.reason {
                TriggerReason::EntropyViolation => "EntropyViolation".to_string(),
                TriggerReason::VAICFailure => "VAICFailure".to_string(),
                TriggerReason::ReputationStale => "ReputationStale".to_string(),
                TriggerReason::AILatencyExceeded => "AILatencyExceeded".to_string(),
                TriggerReason::AIServiceDown => "AIServiceDown".to_string(),
                TriggerReason::RecoveryApproved => "RecoveryApproved".to_string(),
                TriggerReason::GenesisCeremony { stage } => format!("GenesisCeremony:{}", stage),
            },
            height: m.proposed_at_height,
            epoch: m.proposed_at_epoch,
        }
    }

    pub fn into_domain(self) -> ModeTransition {
        ModeTransition {
            direction: match self.direction {
                0 => aiqbft_types::mode::TransitionDirection::Degradation,
                _ => aiqbft_types::mode::TransitionDirection::Recovery,
            },
            from_mode: match self.from_mode {
                0 => ConsensusMode::AiAugmented,
                _ => ConsensusMode::Safe,
            },
            to_mode: match self.to_mode {
                0 => ConsensusMode::AiAugmented,
                _ => ConsensusMode::Safe,
            },
            reason: match self.reason.as_str() {
                "EntropyViolation" => TriggerReason::EntropyViolation,
                "VAICFailure" => TriggerReason::VAICFailure,
                "ReputationStale" => TriggerReason::ReputationStale,
                "AILatencyExceeded" => TriggerReason::AILatencyExceeded,
                "AIServiceDown" => TriggerReason::AIServiceDown,
                "RecoveryApproved" => TriggerReason::RecoveryApproved,
                s if s.starts_with("GenesisCeremony:") => {
                    let parts: Vec<&str> = s.split(':').collect();
                    let stage = parts.get(1).map(|v| v.parse().unwrap_or(0)).unwrap_or(0);
                    TriggerReason::GenesisCeremony { stage }
                }
                _ => TriggerReason::EntropyViolation, // Fallback
            },
            proposed_at_height: self.height,
            proposed_at_epoch: self.epoch,
        }
    }
}
