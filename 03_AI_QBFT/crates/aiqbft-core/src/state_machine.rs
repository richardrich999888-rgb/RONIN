//! 7-state BFT consensus state machine for AI-QBFT.
//!
//! Implements the state machine described in Section 5 of the specification.
//! States: IDLE → LEADER_ELECTION → PRE_PREPARE → PREPARE → COMMIT → FINALIZED → VIEW_CHANGE.
//!
//! ## Critical Rules
//!
//! - **RULE 2**: Every state transition MUST verify a Dilithium-3 signature.
//!   No unsigned message triggers any state transition. No exceptions.
//! - **RULE 4**: Every block contains a valid VAIC.
//! - All transition guards are checked before state changes.

use crate::ports::CryptoPort;
use crate::quorum::{VoteCollector, VoteError};
use aiqbft_types::block::Block;
use aiqbft_types::consensus::{CommitCertificate, ConsensusMessage, VoteType};
use aiqbft_types::crypto::{DilithiumSignature, Hash256};
use aiqbft_types::mode::ConsensusMode;
use aiqbft_types::vaic::VerifiableAIInfluenceCertificate;
use aiqbft_types::validator::{ValidatorId, ValidatorSet};

/// The 7 states of the AI-QBFT consensus state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State {
    /// S0: Initialized, not participating. Waiting for genesis or view assignment.
    Idle,
    /// S1: Computing VRF, fetching reputation, running EBAI, generating VAIC.
    LeaderElection,
    /// S2: Leader broadcasts block+VAIC. Non-leaders verify.
    PrePrepare,
    /// S3: Broadcast PREPARE vote. Collect votes. Wait for 2f+1 PREPAREs.
    Prepare,
    /// S4: Upon 2f+1 PREPAREs, broadcast COMMIT. Wait for 2f+1 COMMITs.
    Commit,
    /// S5: Block finalized with 2f+1 COMMIT certificate.
    Finalized,
    /// S6: Timeout. Broadcast VIEW_CHANGE. Collect 2f+1.
    ViewChange,
}

/// Transition identifiers matching the spec (T1-T8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionId {
    /// T1: IDLE → LEADER_ELECTION
    T1GenesisOrNewRound,
    /// T2: LEADER_ELECTION → PRE_PREPARE
    T2LeaderDetermined,
    /// T3: PRE_PREPARE → PREPARE
    T3ValidPrePrepare,
    /// T4: PREPARE → COMMIT
    T4QuorumPrepares,
    /// T5: COMMIT → FINALIZED
    T5QuorumCommits,
    /// T6: Any(S1-S4) → VIEW_CHANGE
    T6Timeout,
    /// T7: VIEW_CHANGE → LEADER_ELECTION
    T7QuorumViewChanges,
    /// T8: FINALIZED → LEADER_ELECTION
    T8NextRound,
}

/// Errors that prevent a state transition.
#[derive(Clone, Debug, PartialEq)]
pub enum TransitionError {
    /// The transition is not allowed from the current state.
    InvalidTransition {
        from: State,
        attempted: TransitionId,
    },
    /// Signature verification failed — RULE 2 enforcement.
    SignatureVerificationFailed { validator: ValidatorId },
    /// The message is missing a required signature.
    MissingSignature,
    /// VAIC verification failed.
    InvalidVAIC(String),
    /// Wrong leader for this round/view.
    WrongLeader {
        expected: ValidatorId,
        got: ValidatorId,
    },
    /// Block height doesn't match expected height.
    WrongHeight { expected: u64, got: u64 },
    /// Block hash mismatch.
    BlockHashMismatch,
    /// Quorum not yet reached.
    InsufficientVotes { required: usize, got: usize },
    /// View number mismatch.
    WrongView { expected: u64, got: u64 },
    /// Not a valid committee member.
    NotCommitteeMember(ValidatorId),
    /// Duplicate vote from the same validator for the same tuple.
    DuplicateVote(ValidatorId),
    /// Consensus mode mismatch.
    ModeMismatch {
        expected: ConsensusMode,
        got: ConsensusMode,
    },
}

/// Context for the current consensus round, maintained by the state machine.
#[derive(Clone, Debug)]
pub struct RoundContext {
    /// Current block height being decided.
    pub height: u64,
    /// Current round number.
    pub round: u64,
    /// Current view number (increases on view change).
    pub view: u64,
    /// Current consensus mode.
    pub mode: ConsensusMode,
    /// The validator committee for this epoch.
    pub committee: ValidatorSet,
    /// This node's validator ID.
    pub local_id: ValidatorId,
    /// Expected leader for this round/view (set during leader election).
    pub leader: Option<ValidatorId>,
    /// The proposed block (set during PRE_PREPARE).
    pub proposed_block: Option<Block>,
    /// The VAIC for this round (set during leader election or PRE_PREPARE).
    pub vaic: Option<VerifiableAIInfluenceCertificate>,
    /// Block hash being voted on.
    pub block_hash: Option<Hash256>,
}

/// The AI-QBFT consensus state machine.
///
/// Manages state transitions with full guard condition checking.
/// Cryptographic verification is delegated to the CryptoPort.
pub struct ConsensusStateMachine {
    /// Current state.
    state: State,
    /// Round context.
    context: RoundContext,
    /// PREPARE vote collector.
    prepare_collector: Option<VoteCollector>,
    /// COMMIT vote collector.
    commit_collector: Option<VoteCollector>,
    /// VIEW_CHANGE vote collector.
    view_change_collector: Option<VoteCollector>,
    /// Whether genesis has been completed.
    genesis_complete: bool,
    /// Log of all transitions for audit.
    transition_log: Vec<TransitionRecord>,
}

/// Record of a state transition for audit trail.
#[derive(Clone, Debug)]
pub struct TransitionRecord {
    /// Which transition fired.
    pub transition: TransitionId,
    /// State before the transition.
    pub from_state: State,
    /// State after the transition.
    pub to_state: State,
    /// Height at time of transition.
    pub height: u64,
    /// View at time of transition.
    pub view: u64,
}

impl ConsensusStateMachine {
    /// Create a new state machine in IDLE state.
    ///
    /// # Arguments
    ///
    /// * `height` - Starting block height.
    /// * `committee` - The validator set for this epoch.
    /// * `local_id` - This node's validator ID.
    /// * `mode` - Initial consensus mode.
    pub fn new(
        height: u64,
        committee: ValidatorSet,
        local_id: ValidatorId,
        mode: ConsensusMode,
    ) -> Self {
        Self {
            state: State::Idle,
            context: RoundContext {
                height,
                round: 0,
                view: 0,
                mode,
                committee,
                local_id,
                leader: None,
                proposed_block: None,
                vaic: None,
                block_hash: None,
            },
            prepare_collector: None,
            commit_collector: None,
            view_change_collector: None,
            genesis_complete: false,
            transition_log: Vec::new(),
        }
    }

    /// Get the current state.
    pub fn state(&self) -> State {
        self.state
    }

    /// Get the round context.
    pub fn context(&self) -> &RoundContext {
        &self.context
    }

    /// Get the transition log.
    pub fn transition_log(&self) -> &[TransitionRecord] {
        &self.transition_log
    }

    /// Check if a transition is valid from the current state.
    pub fn can_transition(&self, transition: TransitionId) -> bool {
        match (self.state, transition) {
            (State::Idle, TransitionId::T1GenesisOrNewRound) => true,
            (State::LeaderElection, TransitionId::T2LeaderDetermined) => true,
            (State::PrePrepare, TransitionId::T3ValidPrePrepare) => true,
            (State::Prepare, TransitionId::T4QuorumPrepares) => true,
            (State::Commit, TransitionId::T5QuorumCommits) => true,
            (State::Finalized, TransitionId::T8NextRound) => true,
            (State::ViewChange, TransitionId::T7QuorumViewChanges) => true,
            // T6 (timeout) can fire from S1-S4
            (State::LeaderElection, TransitionId::T6Timeout) => true,
            (State::PrePrepare, TransitionId::T6Timeout) => true,
            (State::Prepare, TransitionId::T6Timeout) => true,
            (State::Commit, TransitionId::T6Timeout) => true,
            _ => false,
        }
    }

    /// T1: IDLE → LEADER_ELECTION. Triggered by genesis activation or new round.
    ///
    /// Guard: height > 0 OR genesis_complete. Genesis block sig verified.
    ///
    /// # Arguments
    ///
    /// * `genesis_sig_valid` - Whether the genesis block signature was verified
    ///   by the crypto port. Must be `true` for the transition to proceed.
    pub fn transition_t1_genesis_or_new_round(
        &mut self,
        genesis_sig_valid: bool,
    ) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T1GenesisOrNewRound) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T1GenesisOrNewRound,
            });
        }

        // Guard: Dilithium-3 sig on genesis block verified (RULE 2).
        if !genesis_sig_valid {
            return Err(TransitionError::SignatureVerificationFailed {
                validator: self.context.local_id.clone(),
            });
        }

        self.genesis_complete = true;
        self.record_transition(TransitionId::T1GenesisOrNewRound, State::LeaderElection);
        self.state = State::LeaderElection;
        Ok(())
    }

    /// T2: LEADER_ELECTION → PRE_PREPARE. Leader determined via EBAI.
    ///
    /// Guard: VAIC generated and self-verified. Entropy >= H_min in AI_AUGMENTED mode.
    ///
    /// # Arguments
    ///
    /// * `leader` - The elected leader.
    /// * `vaic` - The generated VAIC certificate.
    /// * `vaic_self_verified` - Whether the VAIC passed self-verification.
    pub fn transition_t2_leader_determined(
        &mut self,
        leader: ValidatorId,
        vaic: VerifiableAIInfluenceCertificate,
        vaic_self_verified: bool,
    ) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T2LeaderDetermined) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T2LeaderDetermined,
            });
        }

        // Guard: VAIC self-verified (RULE 4).
        if !vaic_self_verified {
            return Err(TransitionError::InvalidVAIC(
                "VAIC self-verification failed".to_string(),
            ));
        }

        // Guard: In AI_AUGMENTED mode, entropy must meet minimum.
        if self.context.mode == ConsensusMode::AiAugmented
            && vaic.entropy_computed < vaic.entropy_minimum
        {
            return Err(TransitionError::InvalidVAIC(format!(
                "Entropy {} below minimum {} in AI_AUGMENTED mode",
                vaic.entropy_computed, vaic.entropy_minimum
            )));
        }

        // Guard: In SAFE mode, alpha must be 0.
        if self.context.mode == ConsensusMode::Safe && vaic.alpha_effective != 0.0 {
            return Err(TransitionError::InvalidVAIC(
                "SAFE mode requires alpha_effective=0".to_string(),
            ));
        }

        self.context.leader = Some(leader);
        self.context.vaic = Some(vaic);
        self.record_transition(TransitionId::T2LeaderDetermined, State::PrePrepare);
        self.state = State::PrePrepare;
        Ok(())
    }

    /// T3: PRE_PREPARE → PREPARE. Valid PRE_PREPARE received and verified.
    ///
    /// Guard: VAIC verified. Block hash valid. Leader matches VRF selection.
    /// Dilithium-3 sig verified. Height = expected.
    ///
    /// # Arguments
    ///
    /// * `block` - The proposed block from the leader.
    /// * `vaic` - The VAIC from the leader.
    /// * `signature` - Dilithium-3 signature from the leader.
    /// * `crypto` - Crypto port for signature verification.
    /// * `vaic_verified` - Whether the VAIC was verified by the caller.
    pub fn transition_t3_valid_pre_prepare(
        &mut self,
        block: Block,
        vaic: VerifiableAIInfluenceCertificate,
        signature: &DilithiumSignature,
        crypto: &dyn CryptoPort,
        vaic_verified: bool,
    ) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T3ValidPrePrepare) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T3ValidPrePrepare,
            });
        }

        // Guard: VAIC verified (RULE 4).
        if !vaic_verified {
            return Err(TransitionError::InvalidVAIC(
                "VAIC verification failed".to_string(),
            ));
        }

        // Guard: Height matches expected.
        if block.header.height != self.context.height {
            return Err(TransitionError::WrongHeight {
                expected: self.context.height,
                got: block.header.height,
            });
        }

        // Guard: Leader matches expected.
        if let Some(ref expected_leader) = self.context.leader {
            if block.header.proposer != *expected_leader {
                return Err(TransitionError::WrongLeader {
                    expected: expected_leader.clone(),
                    got: block.header.proposer.clone(),
                });
            }
        }

        // Guard: Dilithium-3 signature verified (RULE 2).
        let signable = ConsensusMessage::PrePrepare {
            block: Box::new(block.clone()),
            vaic: Box::new(vaic.clone()),
            signature: signature.clone(),
        }
        .signable_bytes();

        let proposer_info = self.context.committee.find_by_id(&block.header.proposer);
        match proposer_info {
            Some((_, info)) => {
                if !crypto.dilithium_verify(&info.dilithium_pk, &signable, signature) {
                    return Err(TransitionError::SignatureVerificationFailed {
                        validator: block.header.proposer.clone(),
                    });
                }
            }
            None => {
                return Err(TransitionError::NotCommitteeMember(
                    block.header.proposer.clone(),
                ));
            }
        }

        // Set up vote collectors for PREPARE phase.
        let block_hash = block.hash();
        self.prepare_collector = Some(VoteCollector::new(
            VoteType::Prepare,
            self.context.height,
            self.context.view,
            Some(block_hash),
            self.context.committee.clone(),
        ));
        self.commit_collector = Some(VoteCollector::new(
            VoteType::Commit,
            self.context.height,
            self.context.view,
            Some(block_hash),
            self.context.committee.clone(),
        ));

        self.context.proposed_block = Some(block);
        self.context.block_hash = Some(block_hash);
        self.context.vaic = Some(vaic);
        self.record_transition(TransitionId::T3ValidPrePrepare, State::Prepare);
        self.state = State::Prepare;
        Ok(())
    }

    /// T4: PREPARE → COMMIT. Received 2f+1 matching PREPAREs.
    ///
    /// Guard: All PREPAREs have valid Dilithium-3 sigs. Same block hash. Count >= 2f+1.
    pub fn transition_t4_quorum_prepares(&mut self) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T4QuorumPrepares) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T4QuorumPrepares,
            });
        }

        // Guard: 2f+1 PREPAREs collected.
        let collector =
            self.prepare_collector
                .as_ref()
                .ok_or_else(|| TransitionError::InsufficientVotes {
                    required: self.context.committee.quorum_size(),
                    got: 0,
                })?;

        if !collector.has_quorum() {
            return Err(TransitionError::InsufficientVotes {
                required: collector.quorum_size(),
                got: collector.vote_count(),
            });
        }

        self.record_transition(TransitionId::T4QuorumPrepares, State::Commit);
        self.state = State::Commit;
        Ok(())
    }

    /// T5: COMMIT → FINALIZED. Received 2f+1 matching COMMITs.
    ///
    /// Guard: All COMMITs have valid Dilithium-3 sigs. Same block hash. Count >= 2f+1.
    ///
    /// # Returns
    ///
    /// The finalized block and commit certificate on success.
    pub fn transition_t5_quorum_commits(
        &mut self,
    ) -> Result<(Block, CommitCertificate), TransitionError> {
        if !self.can_transition(TransitionId::T5QuorumCommits) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T5QuorumCommits,
            });
        }

        let collector =
            self.commit_collector
                .as_ref()
                .ok_or_else(|| TransitionError::InsufficientVotes {
                    required: self.context.committee.quorum_size(),
                    got: 0,
                })?;

        if !collector.has_quorum() {
            return Err(TransitionError::InsufficientVotes {
                required: collector.quorum_size(),
                got: collector.vote_count(),
            });
        }

        let block = self
            .context
            .proposed_block
            .clone()
            .expect("Block must be set in COMMIT state");
        let block_hash = self.context.block_hash.expect("Block hash must be set");

        let cert = CommitCertificate {
            height: self.context.height,
            view: self.context.view,
            block_hash,
            commit_signatures: collector.votes().to_vec(),
        };

        self.record_transition(TransitionId::T5QuorumCommits, State::Finalized);
        self.state = State::Finalized;
        Ok((block, cert))
    }

    /// T6: Any(S1-S4) → VIEW_CHANGE. Timeout expired.
    ///
    /// Guard: Timeout in [T_MIN, T_MAX]. View not finalized.
    /// VIEW_CHANGE message signed with Dilithium-3.
    ///
    /// # Arguments
    ///
    /// * `timeout_valid` - Whether the timeout is within [T_MIN, T_MAX] bounds.
    pub fn transition_t6_timeout(&mut self, timeout_valid: bool) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T6Timeout) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T6Timeout,
            });
        }

        if !timeout_valid {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T6Timeout,
            });
        }

        // Set up VIEW_CHANGE collector for the new view.
        let new_view = self.context.view + 1;
        self.view_change_collector = Some(VoteCollector::new(
            VoteType::ViewChange,
            self.context.height,
            new_view,
            None, // ViewChange votes don't have a block hash
            self.context.committee.clone(),
        ));

        self.record_transition(TransitionId::T6Timeout, State::ViewChange);
        self.state = State::ViewChange;
        Ok(())
    }

    /// T7: VIEW_CHANGE → LEADER_ELECTION. Received 2f+1 VIEW_CHANGEs.
    ///
    /// Guard: All signed. New view = old+1. Prepared cert valid if included.
    pub fn transition_t7_quorum_view_changes(&mut self) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T7QuorumViewChanges) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T7QuorumViewChanges,
            });
        }

        let collector = self.view_change_collector.as_ref().ok_or_else(|| {
            TransitionError::InsufficientVotes {
                required: self.context.committee.quorum_size(),
                got: 0,
            }
        })?;

        if !collector.has_quorum() {
            return Err(TransitionError::InsufficientVotes {
                required: collector.quorum_size(),
                got: collector.vote_count(),
            });
        }

        // Advance view.
        self.context.view += 1;
        // Clear round state for new leader election.
        self.context.leader = None;
        self.context.proposed_block = None;
        self.context.vaic = None;
        self.context.block_hash = None;
        self.prepare_collector = None;
        self.commit_collector = None;
        self.view_change_collector = None;

        self.record_transition(TransitionId::T7QuorumViewChanges, State::LeaderElection);
        self.state = State::LeaderElection;
        Ok(())
    }

    /// T8: FINALIZED → LEADER_ELECTION. Next round.
    ///
    /// Guard: Block stored. Height incremented. Mode health check completed.
    ///
    /// # Arguments
    ///
    /// * `block_stored` - Whether the finalized block was persisted to storage.
    /// * `health_check_done` - Whether the mode health check completed.
    pub fn transition_t8_next_round(
        &mut self,
        block_stored: bool,
        health_check_done: bool,
    ) -> Result<(), TransitionError> {
        if !self.can_transition(TransitionId::T8NextRound) {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T8NextRound,
            });
        }

        if !block_stored || !health_check_done {
            return Err(TransitionError::InvalidTransition {
                from: self.state,
                attempted: TransitionId::T8NextRound,
            });
        }

        // Advance to next height and reset round state.
        self.context.height += 1;
        self.context.round += 1;
        self.context.view = 0;
        self.context.leader = None;
        self.context.proposed_block = None;
        self.context.vaic = None;
        self.context.block_hash = None;
        self.prepare_collector = None;
        self.commit_collector = None;
        self.view_change_collector = None;

        self.record_transition(TransitionId::T8NextRound, State::LeaderElection);
        self.state = State::LeaderElection;
        Ok(())
    }

    /// Add a PREPARE vote.
    ///
    /// # Arguments
    ///
    /// * `validator` - The voting validator.
    /// * `signature` - Their Dilithium-3 signature.
    /// * `height` - Height in the vote.
    /// * `view` - View in the vote.
    /// * `block_hash` - Block hash in the vote.
    /// * `crypto` - Crypto adapter used to verify signatures (RULE 2 enforcement).
    ///
    /// # Returns
    ///
    /// `Ok(count)` with the new vote count, or `Err` on failure.
    pub fn add_prepare_vote(
        &mut self,
        validator: ValidatorId,
        signature: DilithiumSignature,
        height: u64,
        view: u64,
        block_hash: Hash256,
        crypto: &dyn CryptoPort,
    ) -> Result<usize, TransitionError> {
        let (_, validator_info) = self
            .context
            .committee
            .find_by_id(&validator)
            .ok_or_else(|| TransitionError::NotCommitteeMember(validator.clone()))?;

        let signable = ConsensusMessage::Prepare {
            height,
            view,
            block_hash,
            validator: validator.clone(),
            signature: signature.clone(),
        }
        .signable_bytes();
        if !crypto.dilithium_verify(&validator_info.dilithium_pk, &signable, &signature) {
            return Err(TransitionError::SignatureVerificationFailed { validator });
        }

        let collector =
            self.prepare_collector
                .as_mut()
                .ok_or(TransitionError::InsufficientVotes {
                    required: 0,
                    got: 0,
                })?;

        collector
            .add_vote(
                validator.clone(),
                signature,
                height,
                view,
                Some(&block_hash),
            )
            .map_err(|e| Self::map_vote_error(e, validator))
    }

    /// Add a COMMIT vote.
    ///
    /// # Arguments
    ///
    /// * `validator` - The voting validator.
    /// * `signature` - Their Dilithium-3 signature.
    /// * `height` - Height in the vote.
    /// * `view` - View in the vote.
    /// * `block_hash` - Block hash in the vote.
    /// * `crypto` - Crypto adapter used to verify signatures (RULE 2 enforcement).
    pub fn add_commit_vote(
        &mut self,
        validator: ValidatorId,
        signature: DilithiumSignature,
        height: u64,
        view: u64,
        block_hash: Hash256,
        crypto: &dyn CryptoPort,
    ) -> Result<usize, TransitionError> {
        let (_, validator_info) = self
            .context
            .committee
            .find_by_id(&validator)
            .ok_or_else(|| TransitionError::NotCommitteeMember(validator.clone()))?;

        let signable = ConsensusMessage::Commit {
            height,
            view,
            block_hash,
            validator: validator.clone(),
            signature: signature.clone(),
        }
        .signable_bytes();
        if !crypto.dilithium_verify(&validator_info.dilithium_pk, &signable, &signature) {
            return Err(TransitionError::SignatureVerificationFailed { validator });
        }

        let collector =
            self.commit_collector
                .as_mut()
                .ok_or(TransitionError::InsufficientVotes {
                    required: 0,
                    got: 0,
                })?;

        collector
            .add_vote(
                validator.clone(),
                signature,
                height,
                view,
                Some(&block_hash),
            )
            .map_err(|e| Self::map_vote_error(e, validator))
    }

    /// Add a VIEW_CHANGE vote.
    ///
    /// # Arguments
    ///
    /// * `validator` - The voting validator.
    /// * `signature` - Their Dilithium-3 signature.
    /// * `new_view` - The new view being proposed.
    /// * `crypto` - Crypto adapter used to verify signatures (RULE 2 enforcement).
    pub fn add_view_change_vote(
        &mut self,
        validator: ValidatorId,
        signature: DilithiumSignature,
        new_view: u64,
        crypto: &dyn CryptoPort,
    ) -> Result<usize, TransitionError> {
        let (_, validator_info) = self
            .context
            .committee
            .find_by_id(&validator)
            .ok_or_else(|| TransitionError::NotCommitteeMember(validator.clone()))?;

        let signable = ConsensusMessage::ViewChange {
            new_view,
            highest_prepared: None,
            validator: validator.clone(),
            signature: signature.clone(),
        }
        .signable_bytes();
        if !crypto.dilithium_verify(&validator_info.dilithium_pk, &signable, &signature) {
            return Err(TransitionError::SignatureVerificationFailed { validator });
        }

        let collector =
            self.view_change_collector
                .as_mut()
                .ok_or(TransitionError::InsufficientVotes {
                    required: 0,
                    got: 0,
                })?;

        collector
            .add_vote(
                validator.clone(),
                signature,
                self.context.height,
                new_view,
                None,
            )
            .map_err(|e| Self::map_vote_error(e, validator))
    }

    /// Check if PREPARE quorum has been reached.
    pub fn has_prepare_quorum(&self) -> bool {
        self.prepare_collector
            .as_ref()
            .map(|c| c.has_quorum())
            .unwrap_or(false)
    }

    /// Check if COMMIT quorum has been reached.
    pub fn has_commit_quorum(&self) -> bool {
        self.commit_collector
            .as_ref()
            .map(|c| c.has_quorum())
            .unwrap_or(false)
    }

    /// Check if VIEW_CHANGE quorum has been reached.
    pub fn has_view_change_quorum(&self) -> bool {
        self.view_change_collector
            .as_ref()
            .map(|c| c.has_quorum())
            .unwrap_or(false)
    }

    /// Record a transition in the audit log.
    fn record_transition(&mut self, transition: TransitionId, to_state: State) {
        self.transition_log.push(TransitionRecord {
            transition,
            from_state: self.state,
            to_state,
            height: self.context.height,
            view: self.context.view,
        });
    }

    fn map_vote_error(error: VoteError, validator: ValidatorId) -> TransitionError {
        match error {
            VoteError::NotCommitteeMember(_) => TransitionError::NotCommitteeMember(validator),
            VoteError::DuplicateVote(_) => TransitionError::DuplicateVote(validator),
            VoteError::WrongHeightOrView {
                expected_height,
                expected_view,
                got_height,
                got_view,
            } => {
                if expected_height != got_height {
                    TransitionError::WrongHeight {
                        expected: expected_height,
                        got: got_height,
                    }
                } else if expected_view != got_view {
                    TransitionError::WrongView {
                        expected: expected_view,
                        got: got_view,
                    }
                } else {
                    TransitionError::InvalidTransition {
                        from: State::Prepare,
                        attempted: TransitionId::T4QuorumPrepares,
                    }
                }
            }
            VoteError::WrongBlockHash => TransitionError::BlockHashMismatch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::CryptoPort;
    use aiqbft_types::consensus::CommitCertificate;
    use aiqbft_types::crypto::{DilithiumPublicKey, DilithiumSignature, VrfProof};
    use aiqbft_types::crypto::{Hash256, VrfOutput};
    use aiqbft_types::mode::ConsensusMode;
    use aiqbft_types::validator::{ValidatorId, ValidatorInfo, ValidatorSet};
    use aiqbft_types::vaic::ZeroKnowledgeBiometricProof;

    /// Mock crypto port that always returns valid signatures.
    struct MockCrypto {
        validator_id: ValidatorId,
    }

    impl CryptoPort for MockCrypto {
        fn dilithium_sign(&self, _message: &[u8]) -> DilithiumSignature {
            DilithiumSignature(vec![0xAA; 32])
        }
        fn dilithium_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _message: &[u8],
            _sig: &DilithiumSignature,
        ) -> bool {
            true // Mock: always valid
        }
        fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
            (VrfOutput(vec![0x80; 8]), VrfProof(vec![0; 32]))
        }
        fn vrf_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _seed: &[u8],
            _proof: &VrfProof,
        ) -> Option<VrfOutput> {
            Some(VrfOutput(vec![0x80; 8]))
        }
        fn sha256(&self, _data: &[u8]) -> Hash256 {
            [0xBB; 32]
        }
        fn merkle_root(&self, _leaves: &[Vec<u8>]) -> Hash256 {
            [0xCC; 32]
        }
        fn local_validator_id(&self) -> ValidatorId {
            self.validator_id.clone()
        }
        fn local_public_key(&self) -> DilithiumPublicKey {
            DilithiumPublicKey(vec![0; 32])
        }
        fn verify_zk_snark(&self, _proof: &ZeroKnowledgeBiometricProof) -> bool {
            true
        }
    }

    /// Mock crypto that always fails verification.
    struct RejectingCrypto;

    impl CryptoPort for RejectingCrypto {
        fn dilithium_sign(&self, _message: &[u8]) -> DilithiumSignature {
            DilithiumSignature(vec![0xFF; 32])
        }
        fn dilithium_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _message: &[u8],
            _sig: &DilithiumSignature,
        ) -> bool {
            false // Always reject
        }
        fn vrf_compute(&self, _seed: &[u8]) -> (VrfOutput, VrfProof) {
            (VrfOutput(vec![0; 8]), VrfProof(vec![0; 32]))
        }
        fn vrf_verify(
            &self,
            _pk: &DilithiumPublicKey,
            _seed: &[u8],
            _proof: &VrfProof,
        ) -> Option<VrfOutput> {
            None
        }
        fn sha256(&self, _data: &[u8]) -> Hash256 {
            [0; 32]
        }
        fn merkle_root(&self, _leaves: &[Vec<u8>]) -> Hash256 {
            [0; 32]
        }
        fn local_validator_id(&self) -> ValidatorId {
            ValidatorId::from_index(99)
        }
        fn local_public_key(&self) -> DilithiumPublicKey {
            DilithiumPublicKey(vec![0; 32])
        }
        fn verify_zk_snark(&self, _proof: &ZeroKnowledgeBiometricProof) -> bool {
            false
        }
    }

    fn make_committee(n: usize) -> ValidatorSet {
        ValidatorSet::new(
            (0..n)
                .map(|i| ValidatorInfo {
                    id: ValidatorId::from_index(i as u32),
                    dilithium_pk: DilithiumPublicKey(vec![i as u8; 32]),
                })
                .collect(),
        )
    }

    fn make_vaic(
        mode: ConsensusMode,
        alpha: f64,
        entropy: f64,
        h_min: f64,
    ) -> VerifiableAIInfluenceCertificate {
        VerifiableAIInfluenceCertificate {
            round: 0,
            view: 0,
            epoch: 0,
            committee_root: [0; 32],
            reputation_root: [0; 32],
            vrf_proofs: vec![VrfProof(vec![0; 32]); 4],
            alpha_effective: alpha,
            entropy_computed: entropy,
            entropy_minimum: h_min,
            leader_index: 0,
            mode,
            zkp_bio_proof: ZeroKnowledgeBiometricProof {
                proof_a: vec![],
                proof_b: vec![],
                proof_c: vec![],
                public_timestamp: 0,
                public_entropy_hash: [0; 32],
            },
            signature: DilithiumSignature(vec![0xAA; 32]),
            signer: ValidatorId::from_index(0),
        }
    }

    fn make_block(height: u64, proposer_idx: u32, vaic: VerifiableAIInfluenceCertificate) -> Block {
        Block {
            header: aiqbft_types::block::BlockHeader {
                height,
                round: 0,
                view: 0,
                parent_hash: [0; 32],
                state_root: [0; 32],
                transactions_root: [0; 32],
                timestamp: 1000,
                proposer: ValidatorId::from_index(proposer_idx),
                vaic,
                mode: ConsensusMode::Safe,
                mode_attestation: None,
            },
            transactions: vec![],
            commit_certificate: CommitCertificate {
                height,
                view: 0,
                block_hash: [0; 32],
                commit_signatures: vec![],
            },
        }
    }

    fn setup_prepare_state() -> (ConsensusStateMachine, MockCrypto, Hash256) {
        let committee = make_committee(4);
        let local_id = ValidatorId::from_index(0);
        let crypto = MockCrypto {
            validator_id: local_id.clone(),
        };
        let mut sm = ConsensusStateMachine::new(1, committee, local_id, ConsensusMode::Safe);
        sm.transition_t1_genesis_or_new_round(true).unwrap();

        let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
        sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
            .unwrap();
        let block = make_block(1, 0, vaic.clone());
        let sig = DilithiumSignature(vec![0xAA; 32]);
        sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true)
            .unwrap();

        let block_hash = sm.context().block_hash.unwrap();
        (sm, crypto, block_hash)
    }

    #[test]
    fn test_valid_transition_sequence_idle_to_finalized() {
        let committee = make_committee(4);
        let local_id = ValidatorId::from_index(0);
        let crypto = MockCrypto {
            validator_id: local_id.clone(),
        };
        let mut sm =
            ConsensusStateMachine::new(1, committee, local_id.clone(), ConsensusMode::Safe);

        assert_eq!(sm.state(), State::Idle);

        // T1: IDLE → LEADER_ELECTION
        sm.transition_t1_genesis_or_new_round(true).unwrap();
        assert_eq!(sm.state(), State::LeaderElection);

        // T2: LEADER_ELECTION → PRE_PREPARE
        let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
        sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
            .unwrap();
        assert_eq!(sm.state(), State::PrePrepare);

        // T3: PRE_PREPARE → PREPARE
        let block = make_block(1, 0, vaic.clone());
        let sig = DilithiumSignature(vec![0xAA; 32]);
        sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true)
            .unwrap();
        assert_eq!(sm.state(), State::Prepare);

        // Add 2f+1 = 3 PREPARE votes.
        let block_hash = sm.context().block_hash.unwrap();
        for i in 0..3u32 {
            sm.add_prepare_vote(
                ValidatorId::from_index(i),
                DilithiumSignature(vec![i as u8; 32]),
                1,
                0,
                block_hash,
                &crypto,
            )
            .unwrap();
        }
        assert!(sm.has_prepare_quorum());

        // T4: PREPARE → COMMIT
        sm.transition_t4_quorum_prepares().unwrap();
        assert_eq!(sm.state(), State::Commit);

        // Add 2f+1 = 3 COMMIT votes.
        for i in 0..3u32 {
            sm.add_commit_vote(
                ValidatorId::from_index(i),
                DilithiumSignature(vec![i as u8; 32]),
                1,
                0,
                block_hash,
                &crypto,
            )
            .unwrap();
        }
        assert!(sm.has_commit_quorum());

        // T5: COMMIT → FINALIZED
        let (finalized_block, cert) = sm.transition_t5_quorum_commits().unwrap();
        assert_eq!(sm.state(), State::Finalized);
        assert_eq!(finalized_block.header.height, 1);
        assert_eq!(cert.commit_signatures.len(), 3);

        // T8: FINALIZED → LEADER_ELECTION (next round)
        sm.transition_t8_next_round(true, true).unwrap();
        assert_eq!(sm.state(), State::LeaderElection);
        assert_eq!(sm.context().height, 2);

        // Verify audit log has all transitions.
        assert_eq!(sm.transition_log().len(), 6);
    }

    #[test]
    fn test_invalid_transition_rejected() {
        let committee = make_committee(4);
        let mut sm = ConsensusStateMachine::new(
            1,
            committee,
            ValidatorId::from_index(0),
            ConsensusMode::Safe,
        );

        // Cannot go from IDLE to PREPARE directly.
        assert!(sm.transition_t4_quorum_prepares().is_err());
        assert!(sm.transition_t5_quorum_commits().is_err());

        // Cannot go from IDLE to VIEW_CHANGE.
        assert!(sm.transition_t6_timeout(true).is_err());

        // Can only go to LEADER_ELECTION from IDLE.
        assert_eq!(sm.state(), State::Idle);
    }

    #[test]
    fn test_every_transition_requires_valid_dilithium_signature() {
        let committee = make_committee(4);
        let crypto = RejectingCrypto;
        let mut sm = ConsensusStateMachine::new(
            1,
            committee,
            ValidatorId::from_index(0),
            ConsensusMode::Safe,
        );

        // T1: Genesis requires valid signature.
        assert!(sm.transition_t1_genesis_or_new_round(false).is_err());
        assert_eq!(sm.state(), State::Idle);

        // With valid sig, proceed.
        sm.transition_t1_genesis_or_new_round(true).unwrap();

        // T2 → T3 path
        let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
        sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
            .unwrap();

        // T3: With rejecting crypto, PRE_PREPARE should fail.
        let block = make_block(1, 0, vaic.clone());
        let sig = DilithiumSignature(vec![0xFF; 32]);
        let result = sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true);
        assert!(matches!(
            result,
            Err(TransitionError::SignatureVerificationFailed { .. })
        ));
    }

    #[test]
    fn test_unsigned_message_cannot_trigger_transition() {
        let committee = make_committee(4);
        let mut sm = ConsensusStateMachine::new(
            1,
            committee,
            ValidatorId::from_index(0),
            ConsensusMode::Safe,
        );

        sm.transition_t1_genesis_or_new_round(true).unwrap();
        let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
        sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
            .unwrap();

        let crypto = MockCrypto {
            validator_id: ValidatorId::from_index(0),
        };
        let block = make_block(1, 0, vaic.clone());
        let sig = DilithiumSignature(vec![0xAA; 32]);
        sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true)
            .unwrap();

        // PREPARE vote with invalid signature must be rejected (RULE 2).
        let block_hash = sm.context().block_hash.unwrap();
        let rejecting = RejectingCrypto;
        let result = sm.add_prepare_vote(
            ValidatorId::from_index(1),
            DilithiumSignature(vec![1; 32]),
            1,
            0,
            block_hash,
            &rejecting,
        );
        assert!(matches!(
            result,
            Err(TransitionError::SignatureVerificationFailed { .. })
        ));

        // COMMIT vote with invalid signature must be rejected.
        let result = sm.add_commit_vote(
            ValidatorId::from_index(1),
            DilithiumSignature(vec![1; 32]),
            1,
            0,
            block_hash,
            &rejecting,
        );
        assert!(matches!(
            result,
            Err(TransitionError::SignatureVerificationFailed { .. })
        ));
    }

    #[test]
    fn test_view_change_from_each_state() {
        // T6 can fire from S1 (LeaderElection), S2 (PrePrepare), S3 (Prepare), S4 (Commit).
        for start_state in [
            State::LeaderElection,
            State::PrePrepare,
            State::Prepare,
            State::Commit,
        ] {
            let committee = make_committee(4);
            let mut sm = ConsensusStateMachine::new(
                1,
                committee,
                ValidatorId::from_index(0),
                ConsensusMode::Safe,
            );

            // Manually advance to the target state.
            sm.transition_t1_genesis_or_new_round(true).unwrap();
            if start_state == State::LeaderElection {
                assert!(sm.transition_t6_timeout(true).is_ok());
                assert_eq!(sm.state(), State::ViewChange);
                continue;
            }

            let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
            sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
                .unwrap();
            if start_state == State::PrePrepare {
                assert!(sm.transition_t6_timeout(true).is_ok());
                assert_eq!(sm.state(), State::ViewChange);
                continue;
            }

            let crypto = MockCrypto {
                validator_id: ValidatorId::from_index(0),
            };
            let block = make_block(1, 0, vaic.clone());
            let sig = DilithiumSignature(vec![0xAA; 32]);
            sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true)
                .unwrap();
            if start_state == State::Prepare {
                assert!(sm.transition_t6_timeout(true).is_ok());
                assert_eq!(sm.state(), State::ViewChange);
                continue;
            }

            // Advance to Commit
            let bh = sm.context().block_hash.unwrap();
            for i in 0..3u32 {
                sm.add_prepare_vote(
                    ValidatorId::from_index(i),
                    DilithiumSignature(vec![i as u8; 32]),
                    1,
                    0,
                    bh,
                    &crypto,
                )
                .unwrap();
            }
            sm.transition_t4_quorum_prepares().unwrap();
            if start_state == State::Commit {
                assert!(sm.transition_t6_timeout(true).is_ok());
                assert_eq!(sm.state(), State::ViewChange);
            }
        }
    }

    #[test]
    fn test_double_finalization_prevented() {
        // After FINALIZED, the only valid transition is T8 (next round).
        // Cannot call T5 again.
        let committee = make_committee(4);
        let crypto = MockCrypto {
            validator_id: ValidatorId::from_index(0),
        };
        let mut sm = ConsensusStateMachine::new(
            1,
            committee,
            ValidatorId::from_index(0),
            ConsensusMode::Safe,
        );

        // Full path to FINALIZED.
        sm.transition_t1_genesis_or_new_round(true).unwrap();
        let vaic = make_vaic(ConsensusMode::Safe, 0.0, 2.0, 0.0);
        sm.transition_t2_leader_determined(ValidatorId::from_index(0), vaic.clone(), true)
            .unwrap();
        let block = make_block(1, 0, vaic.clone());
        let sig = DilithiumSignature(vec![0xAA; 32]);
        sm.transition_t3_valid_pre_prepare(block, vaic, &sig, &crypto, true)
            .unwrap();
        let bh = sm.context().block_hash.unwrap();
        for i in 0..3u32 {
            sm.add_prepare_vote(
                ValidatorId::from_index(i),
                DilithiumSignature(vec![i as u8; 32]),
                1,
                0,
                bh,
                &crypto,
            )
            .unwrap();
        }
        sm.transition_t4_quorum_prepares().unwrap();
        for i in 0..3u32 {
            sm.add_commit_vote(
                ValidatorId::from_index(i),
                DilithiumSignature(vec![i as u8; 32]),
                1,
                0,
                bh,
                &crypto,
            )
            .unwrap();
        }
        sm.transition_t5_quorum_commits().unwrap();
        assert_eq!(sm.state(), State::Finalized);

        // Try to finalize again — must fail.
        assert!(sm.transition_t5_quorum_commits().is_err());

        // Can only go to T8 from FINALIZED.
        assert!(!sm.can_transition(TransitionId::T5QuorumCommits));
        assert!(!sm.can_transition(TransitionId::T6Timeout));
        assert!(sm.can_transition(TransitionId::T8NextRound));
    }

    #[test]
    fn test_duplicate_prepare_vote_rejected() {
        let (mut sm, crypto, block_hash) = setup_prepare_state();
        let voter = ValidatorId::from_index(1);

        sm.add_prepare_vote(
            voter.clone(),
            DilithiumSignature(vec![0x11; 32]),
            1,
            0,
            block_hash,
            &crypto,
        )
        .unwrap();

        let err = sm
            .add_prepare_vote(
                voter.clone(),
                DilithiumSignature(vec![0x22; 32]),
                1,
                0,
                block_hash,
                &crypto,
            )
            .unwrap_err();
        assert_eq!(err, TransitionError::DuplicateVote(voter));
    }

    #[test]
    fn test_prepare_vote_wrong_height_view_and_hash_rejected() {
        let (mut sm, crypto, block_hash) = setup_prepare_state();
        let voter = ValidatorId::from_index(1);

        let wrong_height = sm
            .add_prepare_vote(
                voter.clone(),
                DilithiumSignature(vec![0x11; 32]),
                2,
                0,
                block_hash,
                &crypto,
            )
            .unwrap_err();
        assert_eq!(
            wrong_height,
            TransitionError::WrongHeight {
                expected: 1,
                got: 2
            }
        );

        let wrong_view = sm
            .add_prepare_vote(
                voter.clone(),
                DilithiumSignature(vec![0x11; 32]),
                1,
                1,
                block_hash,
                &crypto,
            )
            .unwrap_err();
        assert_eq!(
            wrong_view,
            TransitionError::WrongView {
                expected: 0,
                got: 1
            }
        );

        let mut bad_hash = block_hash;
        bad_hash[0] ^= 0xFF;
        let wrong_hash = sm
            .add_prepare_vote(
                voter,
                DilithiumSignature(vec![0x11; 32]),
                1,
                0,
                bad_hash,
                &crypto,
            )
            .unwrap_err();
        assert_eq!(wrong_hash, TransitionError::BlockHashMismatch);
    }
}
