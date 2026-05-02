use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum LifecycleState { Registered, Active, Updating, Deprecated, Terminated }

impl LifecycleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Registered  => "Registered",
            Self::Active      => "Active",
            Self::Updating    => "Updating",
            Self::Deprecated  => "Deprecated",
            Self::Terminated  => "Terminated",
        }
    }
    /// Valid transitions from this state.
    pub fn valid_transitions(&self) -> Vec<LifecycleState> {
        match self {
            Self::Registered  => vec![Self::Active],
            Self::Active      => vec![Self::Updating, Self::Deprecated, Self::Terminated],
            Self::Updating    => vec![Self::Active, Self::Terminated],
            Self::Deprecated  => vec![Self::Terminated],
            Self::Terminated  => vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRecord {
    pub agent_id: String,
    pub state: LifecycleState,
    pub capabilities: Vec<String>,
    pub version: String,
    pub creator: String,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionRequest {
    pub agent_id: String,
    pub target_state: LifecycleState,
    pub reason: String,
    pub authorizer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse { pub status: String, pub service: String, pub version: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadyResponse { pub ready: bool, pub agents_managed: usize }
