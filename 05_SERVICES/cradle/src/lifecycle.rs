use std::time::{SystemTime, UNIX_EPOCH};
use crate::types::{AgentRecord, LifecycleState, TransitionRequest};

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

pub fn register(agent_id: &str, creator: &str, capabilities: Vec<String>) -> AgentRecord {
    let now = now_ms();
    AgentRecord {
        agent_id: agent_id.to_owned(),
        state: LifecycleState::Registered,
        capabilities,
        version: "1.0.0".to_owned(),
        creator: creator.to_owned(),
        created_at_ms: now,
        updated_at_ms: now,
    }
}

/// Attempt a state transition. Returns Err if the transition is invalid.
pub fn transition(record: &mut AgentRecord, req: &TransitionRequest) -> Result<(), String> {
    let valid = record.state.valid_transitions();
    if !valid.contains(&req.target_state) {
        return Err(format!(
            "invalid transition: {} -> {}",
            record.state.as_str(), req.target_state.as_str()
        ));
    }
    tracing::info!(
        agent_id = %record.agent_id,
        from = record.state.as_str(),
        to = req.target_state.as_str(),
        authorizer = %req.authorizer,
        "lifecycle transition"
    );
    record.state = req.target_state.clone();
    record.updated_at_ms = now_ms();
    // Capability cascade: on Termination, clear all capabilities
    if record.state == LifecycleState::Terminated {
        record.capabilities.clear();
    }
    Ok(())
}
