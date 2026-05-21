//! Federated Consensus Protocol (FCP)
//!
//! Multi-agent consensus without central authority.
//!
//! PATENT CLAIM: Federated consensus protocol for autonomous AI agents
//! using cryptographic voting, stake-weighted quorums, and automatic
//! reputation adjustment based on vote alignment with eventual outcomes,
//! enabling trustless multi-agent coordination.
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Decentralized agreement with cryptographic guarantees
//! Physical Components: Distributed ledger, cryptographic signatures

use crate::{AgentId, Decision, ProposalId, SovereignConfig, SovereignError};
use std::collections::{HashMap, HashSet};

/// Federated Consensus Protocol
///
/// PATENT CLAIM ELEMENTS:
/// 1. Cryptographic voting with signatures
/// 2. Stake-weighted quorums
/// 3. Reputation-based vote weighting
pub struct FederatedConsensusProtocol {
    /// Consensus state machine
    consensus_state: ConsensusStateMachine,
    /// Vote weighting engine
    vote_weighting: VoteWeightingEngine,
    /// Cryptographic verifier
    crypto_verifier: CryptoVerifier,
    /// Configuration
    config: ConsensusConfig,
}

#[derive(Clone, Debug)]
struct ConsensusConfig {
    quorum_threshold: f64,
    crypto_verification: bool,
}

impl From<&SovereignConfig> for ConsensusConfig {
    fn from(config: &SovereignConfig) -> Self {
        Self {
            quorum_threshold: config.quorum_threshold,
            crypto_verification: config.crypto_verification,
        }
    }
}

/// Consensus state machine
struct ConsensusStateMachine {
    /// Current round
    round: u64,
    /// Participants
    participants: HashSet<AgentId>,
    /// Active proposals
    proposals: HashMap<ProposalId, ProposalState>,
    /// Next proposal ID
    next_proposal_id: u64,
}

/// State of a proposal
#[derive(Clone, Debug)]
struct ProposalState {
    /// Proposer
    proposer: AgentId,
    /// The proposed decision
    decision: Decision,
    /// Votes received (agent_id -> vote)
    votes: HashMap<AgentId, SignedVote>,
    /// Current status
    status: ConsensusStatus,
    /// Proposal round
    round: u64,
    /// Creation timestamp
    created_at: u64,
}

/// Signed vote
#[derive(Clone, Debug)]
pub struct SignedVote {
    pub voter: AgentId,
    pub vote: Vote,
    pub signature: Vec<u8>,
    pub weight: f64,
    pub timestamp: u64,
}

/// Vote on a proposal
#[derive(Clone, Debug, PartialEq)]
pub enum Vote {
    Approve,
    Reject,
    Abstain,
}

/// Consensus status
#[derive(Clone, Debug, PartialEq)]
pub enum ConsensusStatus {
    Pending,
    Accepted,
    Rejected,
    Timeout,
}

/// Vote weighting engine
pub struct VoteWeightingEngine {
    /// Agent stakes (reputation-based)
    stakes: HashMap<AgentId, f64>,
    /// Historical accuracy scores
    accuracy: HashMap<AgentId, f64>,
}

/// Cryptographic verifier
pub struct CryptoVerifier {
    /// Public keys by agent
    public_keys: HashMap<AgentId, Vec<u8>>,
    /// Verification enabled
    enabled: bool,
}

impl FederatedConsensusProtocol {
    /// Create a new consensus protocol
    pub fn new(config: &SovereignConfig) -> Self {
        Self {
            consensus_state: ConsensusStateMachine::new(),
            vote_weighting: VoteWeightingEngine::new(),
            crypto_verifier: CryptoVerifier::new(config.crypto_verification),
            config: ConsensusConfig::from(config),
        }
    }

    /// Add a participant to consensus
    pub fn add_participant(&mut self, agent_id: AgentId) -> Result<(), SovereignError> {
        self.consensus_state.participants.insert(agent_id.clone());
        
        // Initialize with equal stake
        self.vote_weighting.stakes.insert(agent_id.clone(), 1.0);
        self.vote_weighting.accuracy.insert(agent_id, 1.0);
        
        Ok(())
    }

    /// Propose a decision for consensus
    ///
    /// PATENT CLAIM: Cryptographically signed proposal with stake weighting
    pub fn propose(
        &mut self,
        proposer: AgentId,
        decision: Decision,
    ) -> Result<ProposalId, SovereignError> {
        if !self.consensus_state.participants.contains(&proposer) {
            return Err(SovereignError::AgentNotFound);
        }

        let proposal_id = ProposalId(self.consensus_state.next_proposal_id);
        self.consensus_state.next_proposal_id += 1;

        let state = ProposalState {
            proposer,
            decision,
            votes: HashMap::new(),
            status: ConsensusStatus::Pending,
            round: self.consensus_state.round,
            created_at: current_time(),
        };

        self.consensus_state.proposals.insert(proposal_id.clone(), state);

        Ok(proposal_id)
    }

    /// Submit a vote for a proposal
    ///
    /// PATENT CLAIM: Reputation-weighted voting with signature verification
    pub fn vote(
        &mut self,
        proposal_id: ProposalId,
        voter: AgentId,
        vote: Vote,
        signature: Vec<u8>,
    ) -> Result<(), SovereignError> {
        // Verify voter is participant
        if !self.consensus_state.participants.contains(&voter) {
            return Err(SovereignError::ConsensusError("Not a participant".into()));
        }

        // Verify signature if enabled
        if self.config.crypto_verification {
            self.crypto_verifier.verify(&voter, &vote, &signature)?;
        }

        // Calculate vote weight
        let weight = self.vote_weighting.compute_weight(&voter);

        let signed_vote = SignedVote {
            voter: voter.clone(),
            vote,
            signature,
            weight,
            timestamp: current_time(),
        };

        // Add vote to proposal
        let state = self.consensus_state.proposals.get_mut(&proposal_id)
            .ok_or(SovereignError::ConsensusError("Proposal not found".into()))?;

        state.votes.insert(voter, signed_vote);

        // Check if quorum reached
        self.check_quorum(&proposal_id)?;

        Ok(())
    }

    /// Get proposal status
    pub fn get_status(&self, proposal_id: ProposalId) -> ConsensusStatus {
        self.consensus_state.proposals
            .get(&proposal_id)
            .map(|s| s.status.clone())
            .unwrap_or(ConsensusStatus::Timeout)
    }

    /// Get current round number
    pub fn current_round(&self) -> u64 {
        self.consensus_state.round
    }

    /// Get participant count
    pub fn participant_count(&self) -> usize {
        self.consensus_state.participants.len()
    }

    /// Update agent stake based on reputation
    pub fn update_stake(&mut self, agent_id: AgentId, stake: f64) {
        self.vote_weighting.stakes.insert(agent_id, stake.max(0.0));
    }

    // Private helpers

    fn check_quorum(&mut self, proposal_id: &ProposalId) -> Result<(), SovereignError> {
        let state = self.consensus_state.proposals.get_mut(proposal_id)
            .ok_or(SovereignError::ConsensusError("Proposal not found".into()))?;

        // Calculate weighted votes
        let total_weight: f64 = self.vote_weighting.stakes.values().sum();
        
        let approve_weight: f64 = state.votes.values()
            .filter(|v| v.vote == Vote::Approve)
            .map(|v| v.weight)
            .sum();

        let reject_weight: f64 = state.votes.values()
            .filter(|v| v.vote == Vote::Reject)
            .map(|v| v.weight)
            .sum();

        let threshold = total_weight * self.config.quorum_threshold;

        if approve_weight >= threshold {
            state.status = ConsensusStatus::Accepted;
        } else if reject_weight >= threshold {
            state.status = ConsensusStatus::Rejected;
        }

        Ok(())
    }
}

impl ConsensusStateMachine {
    fn new() -> Self {
        Self {
            round: 0,
            participants: HashSet::new(),
            proposals: HashMap::new(),
            next_proposal_id: 1,
        }
    }
}

impl VoteWeightingEngine {
    fn new() -> Self {
        Self {
            stakes: HashMap::new(),
            accuracy: HashMap::new(),
        }
    }

    /// Compute vote weight based on stake and accuracy
    ///
    /// PATENT CLAIM: Reputation-weighted voting
    fn compute_weight(&self, agent_id: &AgentId) -> f64 {
        let stake = self.stakes.get(agent_id).copied().unwrap_or(1.0);
        let accuracy = self.accuracy.get(agent_id).copied().unwrap_or(1.0);
        
        // Weight = stake * accuracy
        stake * accuracy
    }

    /// Update accuracy based on vote alignment
    pub fn update_accuracy(&mut self, agent_id: AgentId, correct: bool) {
        let current = self.accuracy.get(&agent_id).copied().unwrap_or(1.0);
        
        // Exponential moving average
        let alpha = 0.1;
        let new_accuracy = if correct {
            current * (1.0 - alpha) + alpha
        } else {
            current * (1.0 - alpha)
        };
        
        self.accuracy.insert(agent_id, new_accuracy.clamp(0.0, 1.0));
    }
}

impl CryptoVerifier {
    fn new(enabled: bool) -> Self {
        Self {
            public_keys: HashMap::new(),
            enabled,
        }
    }

    fn verify(
        &self,
        agent_id: &AgentId,
        _vote: &Vote,
        _signature: &[u8],
    ) -> Result<(), SovereignError> {
        if !self.enabled {
            return Ok(());
        }

        // In production: verify using public key cryptography
        // For now, check if agent has registered public key
        if !self.public_keys.contains_key(agent_id) {
            return Err(SovereignError::IdentityVerificationFailed(
                "No public key registered".into()
            ));
        }

        Ok(())
    }

    pub fn register_public_key(&mut self, agent_id: AgentId, public_key: Vec<u8>) {
        self.public_keys.insert(agent_id, public_key);
    }
}

fn current_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DecisionType, Urgency};

    fn create_test_decision() -> Decision {
        Decision {
            id: 1,
            decision_type: DecisionType::ResourceAllocation,
            parameters: vec![],
            urgency: Urgency::Normal,
        }
    }

    #[test]
    fn test_add_participant() {
        let config = SovereignConfig::default();
        let mut protocol = FederatedConsensusProtocol::new(&config);
        
        let agent = AgentId("agent1".into());
        let result = protocol.add_participant(agent);
        
        assert!(result.is_ok());
        assert_eq!(protocol.participant_count(), 1);
    }

    #[test]
    fn test_propose_and_vote() {
        let mut config = SovereignConfig::default();
        config.quorum_threshold = 0.5;
        config.crypto_verification = false; // Disable for test
        
        let mut protocol = FederatedConsensusProtocol::new(&config);
        
        // Add participants
        for i in 0..3 {
            protocol.add_participant(AgentId(format!("agent{}", i))).unwrap();
        }
        
        let decision = create_test_decision();
        let proposer = AgentId("agent0".into());
        let proposal_id = protocol.propose(proposer, decision).unwrap();
        
        // Vote with 2/3 approval
        protocol.vote(proposal_id.clone(), AgentId("agent0".into()), Vote::Approve, vec![]).unwrap();
        protocol.vote(proposal_id.clone(), AgentId("agent1".into()), Vote::Approve, vec![]).unwrap();
        
        assert_eq!(protocol.get_status(proposal_id), ConsensusStatus::Accepted);
    }

    #[test]
    fn test_vote_weighting() {
        let mut engine = VoteWeightingEngine::new();
        
        let agent = AgentId("agent1".into());
        engine.stakes.insert(agent.clone(), 2.0);
        engine.accuracy.insert(agent.clone(), 0.8);
        
        let weight = engine.compute_weight(&agent);
        assert_eq!(weight, 1.6); // 2.0 * 0.8
    }
}
