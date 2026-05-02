//! SOVEREIGN - Multi-Agent AI Federation Framework
//!
//! Layer 2 of the KAIRON Multi-Paradigm Framework
//!
//! SOVEREIGN enables secure coordination between autonomous AI agents through
//! cryptographic trust chains, federated consensus, and enforceable contracts.
//!
//! ## Novel Components
//!
//! - **Federated Consensus Protocol (FCP)**: Multi-agent agreement without central authority
//! - **Identity & Trust Chain (ITC)**: Cryptographic agent identity with reputation
//! - **Cross-Agent Contract Protocol (CACP)**: Enforceable inter-agent agreements
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Decentralized coordination with cryptographic guarantees
//! Physical Components: Distributed ledger, cryptographic hardware (HSM)
//! Standards: W3C DID, Verifiable Credentials
//!
//! Copyright © 2025-2026 VANIAN TECHNOLOGIES PRIVATE LIMITED
//! Patent Pending

pub mod consensus;
pub mod trust;
pub mod contracts;
pub mod types;
pub mod did;

pub use consensus::FederatedConsensusProtocol;
pub use trust::IdentityTrustChain;
pub use contracts::CrossAgentContractProtocol;
pub use types::*;

/// SOVEREIGN Layer Version
pub const VERSION: &str = "1.0.0";

/// Layer identifier for cross-layer communication
pub const LAYER_ID: u8 = 2;

/// Create a new SOVEREIGN runtime with default configuration
pub fn create_runtime() -> SovereignRuntime {
    SovereignRuntime::new(SovereignConfig::default())
}

/// SOVEREIGN Runtime - orchestrates all multi-agent federation components
pub struct SovereignRuntime {
    pub consensus: FederatedConsensusProtocol,
    pub trust: IdentityTrustChain,
    pub contracts: CrossAgentContractProtocol,
    config: SovereignConfig,
}

/// Configuration for SOVEREIGN runtime
#[derive(Clone, Debug)]
pub struct SovereignConfig {
    /// Number of agents in federation
    pub federation_size: usize,
    /// Consensus quorum threshold (0.0 - 1.0)
    pub quorum_threshold: f64,
    /// Enable cryptographic verification
    pub crypto_verification: bool,
    /// Enable contract enforcement
    pub contract_enforcement: bool,
    /// Trust score threshold for participation
    pub min_trust_score: f64,
}

impl Default for SovereignConfig {
    fn default() -> Self {
        Self {
            federation_size: 10,
            quorum_threshold: 0.67, // 2/3 majority
            crypto_verification: true,
            contract_enforcement: true,
            min_trust_score: 0.5,
        }
    }
}

impl SovereignRuntime {
    /// Create a new SOVEREIGN runtime
    pub fn new(config: SovereignConfig) -> Self {
        Self {
            consensus: FederatedConsensusProtocol::new(&config),
            trust: IdentityTrustChain::new(&config),
            contracts: CrossAgentContractProtocol::new(&config),
            config,
        }
    }

    /// Register an AI agent to the federation
    pub fn register_agent(&mut self, identity: AgentIdentity) -> Result<AgentId, SovereignError> {
        // Verify agent identity
        if self.config.crypto_verification {
            self.trust.verify_identity(&identity)?;
        }

        // Add to trust chain
        let agent_id = self.trust.register(identity)?;

        // Add to consensus group
        self.consensus.add_participant(agent_id.clone())?;

        Ok(agent_id)
    }

    /// Propose a multi-agent decision for federated consensus
    ///
    /// PATENT CLAIM: Federated consensus for AI agents with cryptographic verification
    pub fn propose_decision(
        &mut self,
        proposer: AgentId,
        decision: Decision,
    ) -> Result<ProposalId, SovereignError> {
        // Check proposer trust score
        let trust_score = self.trust.get_trust_score(&proposer)?;
        if trust_score < self.config.min_trust_score {
            return Err(SovereignError::InsufficientTrust);
        }

        // Propose through consensus
        let proposal_id = self.consensus.propose(proposer, decision)?;

        Ok(proposal_id)
    }

    /// Create a contract between agents
    pub fn create_contract(
        &mut self,
        parties: Vec<AgentId>,
        terms: ContractTerms,
    ) -> Result<ContractId, SovereignError> {
        // Verify all parties are trusted
        for agent in &parties {
            let score = self.trust.get_trust_score(agent)?;
            if score < self.config.min_trust_score {
                return Err(SovereignError::InsufficientTrust);
            }
        }

        // Create contract
        let contract_id = self.contracts.create(parties, terms)?;

        Ok(contract_id)
    }

    /// Execute a contract action
    pub fn execute_contract(
        &mut self,
        contract_id: ContractId,
        executor: AgentId,
        action: ContractAction,
    ) -> Result<ExecutionResult, SovereignError> {
        self.contracts.execute(contract_id, executor, action)
    }

    /// Update agent trust score based on behavior
    pub fn update_trust(
        &mut self,
        agent_id: AgentId,
        delta: f64,
        reason: &str,
    ) -> Result<(), SovereignError> {
        self.trust.update_score(agent_id, delta, reason)
    }

    /// Get federation health metrics
    pub fn get_federation_health(&self) -> FederationHealth {
        FederationHealth {
            total_agents: self.consensus.participant_count(),
            trusted_agents: self.trust.trusted_agent_count(),
            active_contracts: self.contracts.active_contract_count(),
            consensus_round: self.consensus.current_round(),
            avg_trust_score: self.trust.average_trust_score(),
        }
    }
}

/// Agent identity with cryptographic verification
#[derive(Clone, Debug)]
pub struct AgentIdentity {
    /// Decentralized identifier (W3C DID)
    pub did: String,
    /// Public key for verification
    pub public_key: Vec<u8>,
    /// Agent capabilities
    pub capabilities: Vec<String>,
    /// Initial reputation score
    pub initial_reputation: f64,
}

/// Agent identifier
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AgentId(pub String);

/// Multi-agent decision
#[derive(Clone, Debug)]
pub struct Decision {
    pub id: u64,
    pub decision_type: DecisionType,
    pub parameters: Vec<u8>,
    pub urgency: Urgency,
}

/// Types of multi-agent decisions
#[derive(Clone, Debug)]
pub enum DecisionType {
    /// Resource allocation
    ResourceAllocation,
    /// Task assignment
    TaskAssignment,
    /// Policy change
    PolicyChange,
    /// Federation governance
    Governance,
    /// Emergency response
    Emergency,
    /// Custom decision
    Custom(String),
}

/// Decision urgency levels
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Urgency {
    Low,
    Normal,
    High,
    Critical,
}

/// Proposal identifier
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ProposalId(pub u64);

/// Contract terms
#[derive(Clone, Debug)]
pub struct ContractTerms {
    /// Contract type
    pub contract_type: String,
    /// Duration (seconds, 0 = indefinite)
    pub duration_secs: u64,
    /// Obligations for each party
    pub obligations: Vec<Obligation>,
    /// Penalties for breach
    pub penalties: Vec<Penalty>,
}

/// Contract obligation
#[derive(Clone, Debug)]
pub struct Obligation {
    pub party: AgentId,
    pub action: String,
    pub deadline: Option<u64>,
}

/// Contract penalty
#[derive(Clone, Debug)]
pub struct Penalty {
    pub violation_type: String,
    pub trust_penalty: f64,
    pub exclusion_duration: Option<u64>,
}

/// Contract identifier
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ContractId(pub u64);

/// Contract action
#[derive(Clone, Debug)]
pub struct ContractAction {
    pub action_type: String,
    pub parameters: Vec<u8>,
}

/// Contract execution result
#[derive(Clone, Debug)]
pub struct ExecutionResult {
    pub success: bool,
    pub output: Vec<u8>,
    pub trust_impact: f64,
}

/// Federation health metrics
#[derive(Clone, Debug)]
pub struct FederationHealth {
    pub total_agents: usize,
    pub trusted_agents: usize,
    pub active_contracts: usize,
    pub consensus_round: u64,
    pub avg_trust_score: f64,
}

/// SOVEREIGN errors
#[derive(Clone, Debug)]
pub enum SovereignError {
    /// Identity verification failed
    IdentityVerificationFailed(String),
    /// Insufficient trust score
    InsufficientTrust,
    /// Consensus error
    ConsensusError(String),
    /// Contract error
    ContractError(String),
    /// Agent not found
    AgentNotFound,
    /// Trust chain error
    TrustChainError(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_identity(did: &str) -> AgentIdentity {
        AgentIdentity {
            did: did.to_string(),
            public_key: vec![0u8; 32],
            capabilities: vec!["compute".into()],
            initial_reputation: 0.8,
        }
    }

    #[test]
    fn test_sovereign_runtime_creation() {
        let runtime = create_runtime();
        assert!(runtime.config.crypto_verification);
        assert_eq!(runtime.config.quorum_threshold, 0.67);
    }

    #[test]
    fn test_register_agent() {
        let mut runtime = create_runtime();
        let identity = create_test_identity("did:example:agent1");
        
        let result = runtime.register_agent(identity);
        assert!(result.is_ok());
    }

    #[test]
    fn test_federation_health() {
        let runtime = create_runtime();
        let health = runtime.get_federation_health();
        
        assert_eq!(health.total_agents, 0);
        assert!(health.avg_trust_score >= 0.0);
    }
}
