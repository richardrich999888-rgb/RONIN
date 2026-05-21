use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum NegotiationState { Proposed, Countered, Accepted, Rejected, Bound }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilitySet { pub capabilities: Vec<String> }

impl CapabilitySet {
    /// Lattice intersection: keep only capabilities present in both sets.
    pub fn intersect(&self, other: &CapabilitySet) -> CapabilitySet {
        let caps = self.capabilities.iter()
            .filter(|c| other.capabilities.contains(c))
            .cloned().collect();
        CapabilitySet { capabilities: caps }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustBridge {
    pub bridge_id: String,
    pub domain_a: String,
    pub domain_b: String,
    pub granted_scope: CapabilitySet,
    pub ttl_secs: u64,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegotiationProposal {
    pub proposer_id: String,
    pub counterparty_id: String,
    pub proposed_capabilities: Vec<String>,
    pub ttl_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PactAgreement {
    pub pact_id: String,
    pub party_a: String,
    pub party_b: String,
    pub agreed_capabilities: Vec<String>,
    pub state: NegotiationState,
    pub created_at_ms: u64,
    pub ttl_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub active_pacts: usize }
