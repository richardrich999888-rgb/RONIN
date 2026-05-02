//! KINETIC - Advanced Robotics Control Plane
//!
//! Layer 4 of the KAIRON Multi-Paradigm Framework
//!
//! KINETIC provides safety-first robotic control where physical actions are
//! bounded, reversible where possible, and always human-supervisable.
//!
//! ## Novel Components
//!
//! - **Embodied Safety Envelope (ESE)**: Real-time physical action bounds
//! - **Reversible Action Protocol (RAP)**: Undo capability for robot actions
//! - **Human-Robot Governance Interface (HRGI)**: Intent recognition + authority handoff
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Physical safety with force/torque limits at hardware level
//! Physical Components: Robot actuators, force sensors, safety PLCs
//! Standards: ISO 13482 (Service Robots), ISO 10218 (Industrial Robots)
//!
//! Copyright © 2025-2026 VANIAN TECHNOLOGIES PRIVATE LIMITED
//! Patent Pending

pub mod safety;
pub mod reversible;
pub mod governance;
pub mod types;
pub mod robot_controller;

pub use safety::EmbodiedSafetyEnvelope;
pub use reversible::ReversibleActionProtocol;
pub use governance::HumanRobotGovernanceInterface;
pub use types::*;

/// KINETIC Layer Version
pub const VERSION: &str = "1.0.0";

/// Layer identifier for cross-layer communication
pub const LAYER_ID: u8 = 4;

/// Create a new KINETIC runtime with default configuration
pub fn create_runtime() -> KineticRuntime {
    KineticRuntime::new(KineticConfig::default())
}

/// KINETIC Runtime - orchestrates all robotics safety components
pub struct KineticRuntime {
    pub safety: EmbodiedSafetyEnvelope,
    pub reversible: ReversibleActionProtocol,
    pub governance: HumanRobotGovernanceInterface,
    config: KineticConfig,
}

/// Configuration for KINETIC runtime
#[derive(Clone, Debug)]
pub struct KineticConfig {
    /// Maximum force limit (Newtons)
    pub max_force_n: f64,
    /// Maximum velocity (m/s)
    pub max_velocity_ms: f64,
    /// Safety zone radius (meters)
    pub safety_zone_m: f64,
    /// Enable collision prediction
    pub collision_prediction: bool,
    /// Enable reversible actions
    pub reversible_actions: bool,
    /// Human authority level (0.0 = robot autonomous, 1.0 = human full control)
    pub human_authority: f64,
}

impl Default for KineticConfig {
    fn default() -> Self {
        Self {
            max_force_n: 150.0,        // ISO 10218 collaborative limit
            max_velocity_ms: 0.25,     // ISO 10218 reduced speed
            safety_zone_m: 1.5,        // Safety zone around robot
            collision_prediction: true,
            reversible_actions: true,
            human_authority: 0.7,      // Human has significant control
        }
    }
}

impl KineticRuntime {
    /// Create a new KINETIC runtime
    pub fn new(config: KineticConfig) -> Self {
        Self {
            safety: EmbodiedSafetyEnvelope::new(&config),
            reversible: ReversibleActionProtocol::new(&config),
            governance: HumanRobotGovernanceInterface::new(&config),
            config,
        }
    }

    /// Execute a robot action with full safety checks
    ///
    /// PATENT CLAIM: Method for safe robotic execution with:
    /// 1. Pre-action safety envelope computation
    /// 2. Real-time collision prediction
    /// 3. Reversibility classification and logging
    /// 4. Human authority verification
    pub fn execute_action(&mut self, action: RobotAction) -> ActionResult {
        // Step 1: Check human authority
        if !self.governance.is_action_authorized(&action) {
            return Err(ActionError::AuthorizationDenied);
        }

        // Step 2: Compute safety envelope
        let envelope = self.safety.compute_safe_envelope(&action)?;
        
        // Step 3: Verify action is within envelope
        if !self.safety.is_action_safe(&action, &envelope) {
            return Err(ActionError::SafetyViolation(
                "Action exceeds safety envelope".into()
            ));
        }

        // Step 4: Log for reversibility if enabled
        let handle = if self.config.reversible_actions {
            Some(self.reversible.log_action(&action)?)
        } else {
            None
        };

        // Step 5: Execute action (placeholder - actual execution would happen here)
        let result = self.execute_physical(&action)?;

        Ok(ActionSuccess {
            action_id: action.id,
            result,
            reversible_handle: handle,
        })
    }

    /// Undo a previously executed action
    pub fn undo_action(&mut self, handle: ActionHandle) -> UndoResult {
        self.reversible.undo(handle)
    }

    /// Emergency stop all robot motion
    pub fn emergency_stop(&mut self) -> Result<(), ActionError> {
        self.safety.emergency_stop()
    }

    /// Hand off control to human
    pub fn handoff_to_human(&mut self) -> HandoffResult {
        self.governance.handoff_to_human()
    }

    fn execute_physical(&self, _action: &RobotAction) -> Result<Vec<u8>, ActionError> {
        // In production: send to robot controller
        Ok(vec![])
    }
}

/// Robot action representation
#[derive(Clone, Debug)]
pub struct RobotAction {
    /// Unique action ID
    pub id: u64,
    /// Action type
    pub action_type: ActionType,
    /// Target position (x, y, z in meters)
    pub target_position: Option<[f64; 3]>,
    /// Target velocity (m/s)
    pub target_velocity: Option<f64>,
    /// Maximum force allowed
    pub max_force: Option<f64>,
    /// Priority level
    pub priority: ActionPriority,
}

/// Types of robot actions
#[derive(Clone, Debug, PartialEq)]
pub enum ActionType {
    /// Move to position
    MoveTo,
    /// Grasp object
    Grasp,
    /// Release object
    Release,
    /// Rotate joint
    RotateJoint(usize),
    /// Follow trajectory
    FollowTrajectory,
    /// Stop motion
    Stop,
    /// Custom action
    Custom(String),
}

/// Action priority levels
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActionPriority {
    Low,
    Normal,
    High,
    Emergency,
}

/// Handle for reversible actions
#[derive(Clone, Debug)]
pub struct ActionHandle {
    pub id: u64,
    pub timestamp: u64,
    pub is_reversible: bool,
}

/// Successful action result
#[derive(Clone, Debug)]
pub struct ActionSuccess {
    pub action_id: u64,
    pub result: Vec<u8>,
    pub reversible_handle: Option<ActionHandle>,
}

/// Result types
pub type ActionResult = Result<ActionSuccess, ActionError>;
pub type UndoResult = Result<(), ActionError>;
pub type HandoffResult = Result<(), ActionError>;

/// Action errors
#[derive(Clone, Debug)]
pub enum ActionError {
    /// Action not authorized by governance
    AuthorizationDenied,
    /// Safety envelope violation
    SafetyViolation(String),
    /// Action is not reversible
    NotReversible,
    /// Hardware error
    HardwareError(String),
    /// Action not found
    NotFound,
    /// Collision predicted
    CollisionPredicted(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kinetic_runtime_creation() {
        let runtime = create_runtime();
        assert!(runtime.config.collision_prediction);
        assert!(runtime.config.reversible_actions);
    }

    #[test]
    fn test_kinetic_config_default() {
        let config = KineticConfig::default();
        assert_eq!(config.max_force_n, 150.0);
        assert_eq!(config.max_velocity_ms, 0.25);
    }

    #[test]
    fn test_action_creation() {
        let action = RobotAction {
            id: 1,
            action_type: ActionType::MoveTo,
            target_position: Some([1.0, 2.0, 0.5]),
            target_velocity: Some(0.1),
            max_force: Some(50.0),
            priority: ActionPriority::Normal,
        };
        
        assert_eq!(action.id, 1);
        assert_eq!(action.action_type, ActionType::MoveTo);
    }
}
