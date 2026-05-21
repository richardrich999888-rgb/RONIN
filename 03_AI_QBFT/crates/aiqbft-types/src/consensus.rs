//! Consensus message types for the AI-QBFT BFT protocol.
//!
//! All messages carry Dilithium-3 signatures. RULE 2: no unsigned message
//! can trigger any state transition.

use crate::block::Block;
use crate::crypto::{DilithiumSignature, Hash256};
use crate::mode::ConsensusMode;
use crate::vaic::VerifiableAIInfluenceCertificate;
use crate::validator::ValidatorId;

/// Consensus protocol messages exchanged between validators.
///
/// Every variant carries a Dilithium-3 signature (RULE 2).
/// The state machine MUST verify the signature before processing.
#[derive(Clone, Debug, PartialEq)]
pub enum ConsensusMessage {
    /// Phase 1: Leader broadcasts proposed block with VAIC.
    PrePrepare {
        /// The proposed block (includes header with VAIC).
        /// Boxed to avoid large enum variant size difference.
        block: Box<Block>,
        /// Standalone VAIC for easier verification before full block parse.
        vaic: Box<VerifiableAIInfluenceCertificate>,
        /// Dilithium-3 signature by the leader over the block hash.
        signature: DilithiumSignature,
    },
    /// Phase 2: Validator confirms block validity.
    Prepare {
        /// Block height being prepared.
        height: u64,
        /// View number.
        view: u64,
        /// Hash of the block being prepared.
        block_hash: Hash256,
        /// The validator sending this prepare.
        validator: ValidatorId,
        /// Dilithium-3 signature over (height, view, block_hash).
        signature: DilithiumSignature,
    },
    /// Phase 3: Validator commits to the prepared block.
    Commit {
        /// Block height being committed.
        height: u64,
        /// View number.
        view: u64,
        /// Hash of the block being committed.
        block_hash: Hash256,
        /// The validator sending this commit.
        validator: ValidatorId,
        /// Dilithium-3 signature over (height, view, block_hash).
        signature: DilithiumSignature,
    },
    /// Timeout recovery: validator requests view change.
    ViewChange {
        /// The new view being proposed.
        new_view: u64,
        /// Highest prepared certificate, if any (proof of previous progress).
        highest_prepared: Option<PreparedCertificate>,
        /// The validator requesting the view change.
        validator: ValidatorId,
        /// Dilithium-3 signature over (new_view, highest_prepared hash).
        signature: DilithiumSignature,
    },
    /// Mode transition vote: validator votes on a proposed mode change.
    ModeTransitionVote {
        /// The proposed new mode.
        proposed_mode: ConsensusMode,
        /// Epoch for which the vote applies.
        epoch: u64,
        /// The voting validator.
        validator: ValidatorId,
        /// Dilithium-3 signature over (proposed_mode, epoch).
        signature: DilithiumSignature,
    },
}

impl ConsensusMessage {
    /// Extract the validator ID from any message variant.
    pub fn sender(&self) -> &ValidatorId {
        match self {
            ConsensusMessage::PrePrepare { block, .. } => &block.header.proposer,
            ConsensusMessage::Prepare { validator, .. } => validator,
            ConsensusMessage::Commit { validator, .. } => validator,
            ConsensusMessage::ViewChange { validator, .. } => validator,
            ConsensusMessage::ModeTransitionVote { validator, .. } => validator,
        }
    }

    /// Extract the signature from any message variant.
    pub fn signature(&self) -> &DilithiumSignature {
        match self {
            ConsensusMessage::PrePrepare { signature, .. } => signature,
            ConsensusMessage::Prepare { signature, .. } => signature,
            ConsensusMessage::Commit { signature, .. } => signature,
            ConsensusMessage::ViewChange { signature, .. } => signature,
            ConsensusMessage::ModeTransitionVote { signature, .. } => signature,
        }
    }

    /// Produce the canonical signable bytes for this message.
    /// This is what the sender signs and what verifiers reconstruct.
    pub fn signable_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        match self {
            ConsensusMessage::PrePrepare { block, .. } => {
                buf.push(0x01); // message type tag
                buf.extend_from_slice(&block.header.height.to_be_bytes());
                buf.extend_from_slice(&block.header.view.to_be_bytes());
                buf.extend_from_slice(&block.hash());
            }
            ConsensusMessage::Prepare {
                height,
                view,
                block_hash,
                ..
            } => {
                buf.push(0x02);
                buf.extend_from_slice(&height.to_be_bytes());
                buf.extend_from_slice(&view.to_be_bytes());
                buf.extend_from_slice(block_hash);
            }
            ConsensusMessage::Commit {
                height,
                view,
                block_hash,
                ..
            } => {
                buf.push(0x03);
                buf.extend_from_slice(&height.to_be_bytes());
                buf.extend_from_slice(&view.to_be_bytes());
                buf.extend_from_slice(block_hash);
            }
            ConsensusMessage::ViewChange {
                new_view,
                highest_prepared,
                ..
            } => {
                buf.push(0x04);
                buf.extend_from_slice(&new_view.to_be_bytes());
                if let Some(cert) = highest_prepared {
                    buf.push(0x01); // has certificate
                    buf.extend_from_slice(&cert.height.to_be_bytes());
                    buf.extend_from_slice(&cert.view.to_be_bytes());
                    buf.extend_from_slice(&cert.block_hash);
                } else {
                    buf.push(0x00); // no certificate
                }
            }
            ConsensusMessage::ModeTransitionVote {
                proposed_mode,
                epoch,
                ..
            } => {
                buf.push(0x05);
                buf.push(match proposed_mode {
                    ConsensusMode::AiAugmented => 0u8,
                    ConsensusMode::Safe => 1u8,
                });
                buf.extend_from_slice(&epoch.to_be_bytes());
            }
        }
        buf
    }
}

/// Vote type for tracking message collection in the state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoteType {
    /// A PREPARE vote.
    Prepare,
    /// A COMMIT vote.
    Commit,
    /// A VIEW_CHANGE vote.
    ViewChange,
    /// A mode transition vote.
    ModeTransition,
}

/// A certificate proving a block was prepared (received 2f+1 PREPARE votes).
/// Included in VIEW_CHANGE messages to prove prior progress.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedCertificate {
    /// Block height that was prepared.
    pub height: u64,
    /// View in which it was prepared.
    pub view: u64,
    /// Hash of the prepared block.
    pub block_hash: Hash256,
    /// The 2f+1 PREPARE signatures.
    pub prepare_signatures: Vec<(ValidatorId, DilithiumSignature)>,
}

/// Certificate proving a block was committed (received 2f+1 COMMIT votes).
/// Stored in finalized blocks as proof of consensus.
#[derive(Clone, Debug, PartialEq)]
pub struct CommitCertificate {
    /// Block height that was committed.
    pub height: u64,
    /// View in which it was committed.
    pub view: u64,
    /// Hash of the committed block.
    pub block_hash: Hash256,
    /// The 2f+1 COMMIT signatures.
    pub commit_signatures: Vec<(ValidatorId, DilithiumSignature)>,
}
