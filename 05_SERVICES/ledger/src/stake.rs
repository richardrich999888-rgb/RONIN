use std::time::{SystemTime, UNIX_EPOCH};
use crate::types::StakeRecord;

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

pub fn create_stake(agent_id: &str, amount_cents: u64, lock_secs: u64) -> StakeRecord {
    StakeRecord {
        agent_id: agent_id.to_owned(),
        amount_cents,
        currency: "USD".to_owned(),
        locked_until_ms: now_ms() + lock_secs * 1000,
    }
}

pub fn is_locked(stake: &StakeRecord) -> bool { now_ms() < stake.locked_until_ms }
