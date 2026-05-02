//! DTO mappings between Core Domain types and Tonic generated Protobuf types.
//!
//! RULE 7 requires `aiqbft-types` to have zero external dependencies, including `prost` and `tonic`.
//! Therefore, we map domain types to Protobuf DTOs here in the networking layer.

use crate::grpc;
use aiqbft_types::block::{Block, BlockHeader, Transaction};
use aiqbft_types::consensus::{CommitCertificate, ConsensusMessage, PreparedCertificate};
use aiqbft_types::crypto::{DilithiumSignature, VrfProof};
use aiqbft_types::mode::{
    AttestationVote, ConsensusMode, ModeAttestation, ModeTransition, TransitionDirection,
    TriggerReason,
};
use aiqbft_types::vaic::{VerifiableAIInfluenceCertificate, ZeroKnowledgeBiometricProof};
use aiqbft_types::validator::ValidatorId;

// --- Block & VAIC ---

pub fn vaic_to_proto(v: &VerifiableAIInfluenceCertificate) -> grpc::VaicProto {
    grpc::VaicProto {
        round: v.round,
        view: v.view,
        epoch: v.epoch,
        committee_root: v.committee_root.to_vec(),
        reputation_root: v.reputation_root.to_vec(),
        vrf_proofs: v.vrf_proofs.iter().map(|p| p.0.clone()).collect(),
        alpha_effective: v.alpha_effective,
        entropy_computed: v.entropy_computed,
        entropy_minimum: v.entropy_minimum,
        leader_index: v.leader_index,
        mode: match v.mode {
            ConsensusMode::AiAugmented => grpc::ConsensusMode::AiAugmented as u32,
            ConsensusMode::Safe => grpc::ConsensusMode::Safe as u32,
        },
        signature: v.signature.0.clone(),
        signer: v.signer.0.clone(),
        // ZKP bio proof fields for block hash consistency
        zkp_proof_a: v.zkp_bio_proof.proof_a.clone(),
        zkp_proof_b: v.zkp_bio_proof.proof_b.clone(),
        zkp_proof_c: v.zkp_bio_proof.proof_c.clone(),
        zkp_public_timestamp: v.zkp_bio_proof.public_timestamp,
        zkp_public_entropy_hash: v.zkp_bio_proof.public_entropy_hash.to_vec(),
    }
}

pub fn vaic_from_proto(p: &grpc::VaicProto) -> Result<VerifiableAIInfluenceCertificate, String> {
    let mut committee_root = [0u8; 32];
    let mut reputation_root = [0u8; 32];

    if p.committee_root.len() != 32 || p.reputation_root.len() != 32 {
        return Err("Invalid root length".to_string());
    }
    committee_root.copy_from_slice(&p.committee_root);
    reputation_root.copy_from_slice(&p.reputation_root);

    Ok(VerifiableAIInfluenceCertificate {
        round: p.round,
        view: p.view,
        epoch: p.epoch,
        committee_root,
        reputation_root,
        vrf_proofs: p
            .vrf_proofs
            .iter()
            .map(|bytes| VrfProof(bytes.clone()))
            .collect(),
        alpha_effective: p.alpha_effective,
        entropy_computed: p.entropy_computed,
        entropy_minimum: p.entropy_minimum,
        leader_index: p.leader_index,
        mode: match p.mode {
            0 => ConsensusMode::AiAugmented,
            _ => ConsensusMode::Safe,
        },
        zkp_bio_proof: {
            let mut entropy_hash = [0u8; 32];
            if p.zkp_public_entropy_hash.len() == 32 {
                entropy_hash.copy_from_slice(&p.zkp_public_entropy_hash);
            }
            ZeroKnowledgeBiometricProof {
                proof_a: p.zkp_proof_a.clone(),
                proof_b: p.zkp_proof_b.clone(),
                proof_c: p.zkp_proof_c.clone(),
                public_timestamp: p.zkp_public_timestamp,
                public_entropy_hash: entropy_hash,
            }
        },
        signature: DilithiumSignature(p.signature.clone()),
        signer: ValidatorId(p.signer.clone()),
    })
}

pub fn header_to_proto(h: &BlockHeader) -> grpc::BlockHeaderProto {
    grpc::BlockHeaderProto {
        height: h.height,
        round: h.round,
        view: h.view,
        parent_hash: h.parent_hash.to_vec(),
        state_root: h.state_root.to_vec(),
        transactions_root: h.transactions_root.to_vec(),
        timestamp: h.timestamp,
        proposer: h.proposer.0.clone(),
        vaic: Some(vaic_to_proto(&h.vaic)),
        mode: match h.mode {
            ConsensusMode::AiAugmented => grpc::ConsensusMode::AiAugmented as i32,
            ConsensusMode::Safe => grpc::ConsensusMode::Safe as i32,
        },
        mode_attestation: h.mode_attestation.as_ref().map(mode_attestation_to_proto),
    }
}

pub fn header_from_proto(p: &grpc::BlockHeaderProto) -> Result<BlockHeader, String> {
    let mut parent_hash = [0u8; 32];
    let mut state_root = [0u8; 32];
    let mut tx_root = [0u8; 32];

    if p.parent_hash.len() != 32 || p.state_root.len() != 32 || p.transactions_root.len() != 32 {
        return Err("Invalid root length in header".to_string());
    }
    parent_hash.copy_from_slice(&p.parent_hash);
    state_root.copy_from_slice(&p.state_root);
    tx_root.copy_from_slice(&p.transactions_root);

    let vaic = vaic_from_proto(p.vaic.as_ref().ok_or("Missing VAIC")?)?;

    let attestation = match &p.mode_attestation {
        Some(att_proto) => Some(mode_attestation_from_proto(att_proto)?),
        None => None,
    };

    Ok(BlockHeader {
        height: p.height,
        round: p.round,
        view: p.view,
        parent_hash,
        state_root,
        transactions_root: tx_root,
        timestamp: p.timestamp,
        proposer: ValidatorId(p.proposer.clone()),
        vaic,
        mode: match p.mode {
            0 => ConsensusMode::AiAugmented,
            _ => ConsensusMode::Safe,
        },
        mode_attestation: attestation,
    })
}

pub fn block_to_proto(b: &Block) -> grpc::BlockProto {
    grpc::BlockProto {
        header: Some(header_to_proto(&b.header)),
        transactions: b.transactions.iter().map(|t| t.data.clone()).collect(),
        commit_certificate: Some(commit_cert_to_proto(&b.commit_certificate)),
    }
}

pub fn block_from_proto(p: &grpc::BlockProto) -> Result<Block, String> {
    let header = header_from_proto(p.header.as_ref().ok_or("Missing header")?)?;
    let transactions = p
        .transactions
        .iter()
        .map(|d| Transaction { data: d.clone() })
        .collect();
    let cert = commit_cert_from_proto(p.commit_certificate.as_ref().ok_or("Missing commit cert")?)?;

    Ok(Block {
        header,
        transactions,
        commit_certificate: cert,
    })
}

// --- Mode Attestations ---

pub fn mode_transition_to_proto(m: &ModeTransition) -> grpc::ModeTransitionProto {
    grpc::ModeTransitionProto {
        direction: match m.direction {
            TransitionDirection::Degradation => grpc::TransitionDirectionProto::TransitionDirectionDegradation as i32,
            TransitionDirection::Recovery => grpc::TransitionDirectionProto::TransitionDirectionRecovery as i32,
        },
        from_mode: match m.from_mode {
            ConsensusMode::AiAugmented => grpc::ConsensusMode::AiAugmented as i32,
            ConsensusMode::Safe => grpc::ConsensusMode::Safe as i32,
        },
        to_mode: match m.to_mode {
            ConsensusMode::AiAugmented => grpc::ConsensusMode::AiAugmented as i32,
            ConsensusMode::Safe => grpc::ConsensusMode::Safe as i32,
        },
        trigger_reason: match &m.reason {
            TriggerReason::EntropyViolation => "EntropyViolation".to_string(),
            TriggerReason::VAICFailure => "VAICFailure".to_string(),
            TriggerReason::ReputationStale => "ReputationStale".to_string(),
            TriggerReason::AILatencyExceeded => "AiLatencyExceeded".to_string(),
            TriggerReason::AIServiceDown => "AiServiceDown".to_string(),
            TriggerReason::RecoveryApproved => "RecoveryApproved".to_string(),
            TriggerReason::GenesisCeremony { .. } => "GenesisCeremony".to_string(),
        },
        proposed_at_height: m.proposed_at_height,
        proposed_at_epoch: m.proposed_at_epoch,
    }
}

pub fn mode_transition_from_proto(p: &grpc::ModeTransitionProto) -> Result<ModeTransition, String> {
    Ok(ModeTransition {
        direction: match p.direction {
            0 => TransitionDirection::Degradation,
            _ => TransitionDirection::Recovery,
        },
        from_mode: match p.from_mode {
            0 => ConsensusMode::AiAugmented,
            _ => ConsensusMode::Safe,
        },
        to_mode: match p.to_mode {
            0 => ConsensusMode::AiAugmented,
            _ => ConsensusMode::Safe,
        },
        reason: match p.trigger_reason.as_str() {
            "EntropyViolation" => TriggerReason::EntropyViolation,
            "VAICFailure" => TriggerReason::VAICFailure,
            "ReputationStale" => TriggerReason::ReputationStale,
            "AiLatencyExceeded" => TriggerReason::AILatencyExceeded,
            "AiServiceDown" => TriggerReason::AIServiceDown,
            "RecoveryApproved" => TriggerReason::RecoveryApproved,
            _ => TriggerReason::GenesisCeremony { stage: 0 },
        },
        proposed_at_height: p.proposed_at_height,
        proposed_at_epoch: p.proposed_at_epoch,
    })
}

pub fn mode_attestation_to_proto(m: &ModeAttestation) -> grpc::ModeAttestationProto {
    grpc::ModeAttestationProto {
        transition: Some(mode_transition_to_proto(&m.transition)),
        evidence: m.evidence.clone(),
        evidence_hash: m.evidence_hash.to_vec(),
        attestation_signatures: m
            .attestation_signatures
            .iter()
            .map(|v| grpc::ValidatorSignatureProto {
                validator_id: v.validator_id.0.clone(),
                signature: v.signature.0.clone(),
            })
            .collect(),
    }
}

pub fn mode_attestation_from_proto(
    p: &grpc::ModeAttestationProto,
) -> Result<ModeAttestation, String> {
    let transition = mode_transition_from_proto(p.transition.as_ref().ok_or("Missing trans")?)?;
    let mut evidence_hash = [0u8; 32];
    if p.evidence_hash.len() != 32 {
        return Err("Invalid hash".to_string());
    }
    evidence_hash.copy_from_slice(&p.evidence_hash);

    let votes = p
        .attestation_signatures
        .iter()
        .map(|v| AttestationVote {
            validator_id: ValidatorId(v.validator_id.clone()),
            signature: DilithiumSignature(v.signature.clone()),
        })
        .collect();

    Ok(ModeAttestation {
        transition,
        evidence: p.evidence.clone(),
        evidence_hash,
        attestation_signatures: votes,
    })
}

// --- Consensus Messages ---

pub fn commit_cert_to_proto(c: &CommitCertificate) -> grpc::CommitCertificateProto {
    grpc::CommitCertificateProto {
        height: c.height,
        view: c.view,
        block_hash: c.block_hash.to_vec(),
        commit_signatures: c
            .commit_signatures
            .iter()
            .map(|(v, s)| grpc::ValidatorSignatureProto {
                validator_id: v.0.clone(),
                signature: s.0.clone(),
            })
            .collect(),
    }
}

pub fn commit_cert_from_proto(
    p: &grpc::CommitCertificateProto,
) -> Result<CommitCertificate, String> {
    let mut block_hash = [0u8; 32];
    if p.block_hash.len() != 32 {
        return Err("Invalid hash".to_string());
    }
    block_hash.copy_from_slice(&p.block_hash);

    let sigs = p
        .commit_signatures
        .iter()
        .map(|v| {
            (
                ValidatorId(v.validator_id.clone()),
                DilithiumSignature(v.signature.clone()),
            )
        })
        .collect();

    Ok(CommitCertificate {
        height: p.height,
        view: p.view,
        block_hash,
        commit_signatures: sigs,
    })
}

pub fn prepared_cert_to_proto(c: &PreparedCertificate) -> grpc::PreparedCertificateProto {
    grpc::PreparedCertificateProto {
        height: c.height,
        view: c.view,
        block_hash: c.block_hash.to_vec(),
        prepare_signatures: c
            .prepare_signatures
            .iter()
            .map(|(v, s)| grpc::ValidatorSignatureProto {
                validator_id: v.0.clone(),
                signature: s.0.clone(),
            })
            .collect(),
    }
}

pub fn prepared_cert_from_proto(
    p: &grpc::PreparedCertificateProto,
) -> Result<PreparedCertificate, String> {
    let mut block_hash = [0u8; 32];
    if p.block_hash.len() != 32 {
        return Err("Invalid hash".to_string());
    }
    block_hash.copy_from_slice(&p.block_hash);

    let sigs = p
        .prepare_signatures
        .iter()
        .map(|v| {
            (
                ValidatorId(v.validator_id.clone()),
                DilithiumSignature(v.signature.clone()),
            )
        })
        .collect();

    Ok(PreparedCertificate {
        height: p.height,
        view: p.view,
        block_hash,
        prepare_signatures: sigs,
    })
}

pub fn consensus_msg_to_proto(m: &ConsensusMessage) -> grpc::ConsensusMessageProto {
    let message = match m {
        ConsensusMessage::PrePrepare {
            block,
            vaic,
            signature,
        } => grpc::consensus_message_proto::Message::PrePrepare(grpc::PrePrepareProto {
            block: Some(block_to_proto(block)),
            vaic: Some(vaic_to_proto(vaic)),
            signature: signature.0.clone(),
        }),
        ConsensusMessage::Prepare {
            height,
            view,
            block_hash,
            validator,
            signature,
        } => grpc::consensus_message_proto::Message::Prepare(grpc::PrepareProto {
            height: *height,
            view: *view,
            block_hash: block_hash.to_vec(),
            validator_id: validator.0.clone(),
            signature: signature.0.clone(),
        }),
        ConsensusMessage::Commit {
            height,
            view,
            block_hash,
            validator,
            signature,
        } => grpc::consensus_message_proto::Message::Commit(grpc::CommitProto {
            height: *height,
            view: *view,
            block_hash: block_hash.to_vec(),
            validator_id: validator.0.clone(),
            signature: signature.0.clone(),
        }),
        ConsensusMessage::ViewChange {
            new_view,
            highest_prepared,
            validator,
            signature,
        } => grpc::consensus_message_proto::Message::ViewChange(grpc::ViewChangeProto {
            new_view: *new_view,
            highest_prepared: highest_prepared.as_ref().map(prepared_cert_to_proto),
            validator_id: validator.0.clone(),
            signature: signature.0.clone(),
        }),
        ConsensusMessage::ModeTransitionVote {
            proposed_mode,
            epoch,
            validator,
            signature,
        } => grpc::consensus_message_proto::Message::ModeTransitionVote(
            grpc::ModeTransitionVoteProto {
                proposed_mode: match proposed_mode {
                    ConsensusMode::AiAugmented => grpc::ConsensusMode::AiAugmented as i32,
                    ConsensusMode::Safe => grpc::ConsensusMode::Safe as i32,
                },
                epoch: *epoch,
                validator_id: validator.0.clone(),
                signature: signature.0.clone(),
            },
        ),
    };

    grpc::ConsensusMessageProto {
        message: Some(message),
    }
}

pub fn consensus_msg_from_proto(
    p: &grpc::ConsensusMessageProto,
) -> Result<ConsensusMessage, String> {
    let message = p.message.as_ref().ok_or("Missing message")?;
    match message {
        grpc::consensus_message_proto::Message::PrePrepare(pp) => {
            Ok(ConsensusMessage::PrePrepare {
                block: Box::new(block_from_proto(pp.block.as_ref().ok_or("No block")?)?),
                vaic: Box::new(vaic_from_proto(pp.vaic.as_ref().ok_or("No vaic")?)?),
                signature: DilithiumSignature(pp.signature.clone()),
            })
        }
        grpc::consensus_message_proto::Message::Prepare(p) => {
            let mut block_hash = [0u8; 32];
            if p.block_hash.len() != 32 {
                return Err("bad hash".to_string());
            }
            block_hash.copy_from_slice(&p.block_hash);
            Ok(ConsensusMessage::Prepare {
                height: p.height,
                view: p.view,
                block_hash,
                validator: ValidatorId(p.validator_id.clone()),
                signature: DilithiumSignature(p.signature.clone()),
            })
        }
        grpc::consensus_message_proto::Message::Commit(c) => {
            let mut block_hash = [0u8; 32];
            if c.block_hash.len() != 32 {
                return Err("bad hash".to_string());
            }
            block_hash.copy_from_slice(&c.block_hash);
            Ok(ConsensusMessage::Commit {
                height: c.height,
                view: c.view,
                block_hash,
                validator: ValidatorId(c.validator_id.clone()),
                signature: DilithiumSignature(c.signature.clone()),
            })
        }
        grpc::consensus_message_proto::Message::ViewChange(vc) => {
            let highest = match &vc.highest_prepared {
                Some(p) => Some(prepared_cert_from_proto(p)?),
                None => None,
            };
            Ok(ConsensusMessage::ViewChange {
                new_view: vc.new_view,
                highest_prepared: highest,
                validator: ValidatorId(vc.validator_id.clone()),
                signature: DilithiumSignature(vc.signature.clone()),
            })
        }
        grpc::consensus_message_proto::Message::ModeTransitionVote(mv) => {
            Ok(ConsensusMessage::ModeTransitionVote {
                proposed_mode: match mv.proposed_mode {
                    0 => ConsensusMode::AiAugmented,
                    _ => ConsensusMode::Safe,
                },
                epoch: mv.epoch,
                validator: ValidatorId(mv.validator_id.clone()),
                signature: DilithiumSignature(mv.signature.clone()),
            })
        }
    }
}
