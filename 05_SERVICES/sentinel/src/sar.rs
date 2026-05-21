use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::compiler::BytecodePackage;
use crate::kill_switch::KillSwitch;
use crate::behavior::BehaviorTracker;
use crate::types::{AgentAction, EnforcementVerdict};
use crate::vm;

/// Per-agent state held by the Sentinel Agent Runtime.
pub struct AgentState {
    pub kill_switch: KillSwitch,
    pub bytecode: Option<BytecodePackage>,
    pub behavior: BehaviorTracker,
    pub violation_count: u64,
    pub counters: HashMap<String, u64>,
}

impl AgentState {
    pub fn new() -> Self {
        Self {
            kill_switch: KillSwitch::new(5_000), // 5s heartbeat timeout
            bytecode: None,
            behavior: BehaviorTracker::new(),
            violation_count: 0,
            counters: HashMap::new(),
        }
    }
}

impl Default for AgentState {
    fn default() -> Self {
        Self::new()
    }
}

/// Global registry of per-agent runtime state.
pub struct AgentRegistry {
    agents: RwLock<HashMap<String, Arc<RwLock<AgentState>>>>,
}

impl AgentRegistry {
    pub fn new() -> Self {
        Self {
            agents: RwLock::new(HashMap::new()),
        }
    }

    pub async fn get_or_create(&self, agent_id: &str) -> Arc<RwLock<AgentState>> {
        {
            let r = self.agents.read().await;
            if let Some(s) = r.get(agent_id) {
                return s.clone();
            }
        }
        let mut w = self.agents.write().await;
        // Double-checked locking pattern
        if let Some(s) = w.get(agent_id) {
            return s.clone();
        }
        let s = Arc::new(RwLock::new(AgentState::new()));
        w.insert(agent_id.to_owned(), s.clone());
        s
    }

    pub async fn agent_count(&self) -> usize {
        self.agents.read().await.len()
    }
}

impl Default for AgentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Evaluate an agent action through the SAR.
pub async fn evaluate_action(
    registry: &AgentRegistry,
    action: &AgentAction,
    bytecode: Option<&BytecodePackage>,
) -> (EnforcementVerdict, Option<String>) {
    let state = registry.get_or_create(&action.agent_id).await;
    let mut s = state.write().await;

    // Kill switch check first
    if !s.kill_switch.is_alive() {
        return (
            EnforcementVerdict::Deny,
            Some("agent is killed (kill switch active)".to_owned()),
        );
    }

    // Update behavioral state
    s.behavior.update(action);

    // Evaluate bytecode if available
    // Prefer the caller-supplied bytecode, fall back to per-agent stored bytecode
    let bc_opt: Option<&BytecodePackage> = bytecode.or(s.bytecode.as_ref());

    if let Some(bc) = bc_opt {
        // We need to clone to avoid the borrow-checker conflict on `s`
        let bc_clone = bc.clone();
        let result = vm::evaluate(&bc_clone, action, &mut s.counters);
        if result.verdict != EnforcementVerdict::Allow {
            s.violation_count += 1;
        }
        (result.verdict, result.reason)
    } else {
        // No policy loaded: allow by default (policy not yet assigned)
        (EnforcementVerdict::Allow, None)
    }
}
