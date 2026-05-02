use std::time::{SystemTime, UNIX_EPOCH};
use crate::types::CostEntry;

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

pub fn record_cost(agent_id: &str, delegation_chain: Vec<String>, amount_cents: u64, description: &str) -> CostEntry {
    CostEntry { agent_id: agent_id.to_owned(), delegation_chain, amount_cents, description: description.to_owned(), timestamp_ms: now_ms() }
}

/// Propagate cost up the delegation chain: each ancestor bears a proportional share.
pub fn propagate_cost(entry: &CostEntry) -> Vec<(String, u64)> {
    if entry.delegation_chain.is_empty() { return vec![]; }
    let n = entry.delegation_chain.len() as u64;
    entry.delegation_chain.iter().enumerate().map(|(i, principal)| {
        // Higher ancestors bear less (proportional to inverse depth)
        let share = entry.amount_cents / (n * (i as u64 + 1));
        (principal.clone(), share)
    }).collect()
}
