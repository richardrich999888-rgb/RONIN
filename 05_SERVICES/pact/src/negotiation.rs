use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use crate::types::{CapabilitySet, NegotiationProposal, NegotiationState, PactAgreement};

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

/// Three-phase negotiation: propose → counter/accept → bind.
pub fn propose(req: &NegotiationProposal) -> PactAgreement {
    PactAgreement {
        pact_id: format!("pact_{}", &Uuid::new_v4().to_string().replace('-', "")[..12]),
        party_a: req.proposer_id.clone(),
        party_b: req.counterparty_id.clone(),
        agreed_capabilities: vec![], // empty until accepted
        state: NegotiationState::Proposed,
        created_at_ms: now_ms(),
        ttl_secs: req.ttl_secs,
    }
}

pub fn accept(pact: &mut PactAgreement, proposal: &NegotiationProposal, counterparty_caps: &[String]) {
    let a = CapabilitySet { capabilities: proposal.proposed_capabilities.clone() };
    let b = CapabilitySet { capabilities: counterparty_caps.to_vec() };
    pact.agreed_capabilities = a.intersect(&b).capabilities;
    pact.state = NegotiationState::Accepted;
}

pub fn bind(pact: &mut PactAgreement) {
    if pact.state == NegotiationState::Accepted {
        pact.state = NegotiationState::Bound;
    }
}
