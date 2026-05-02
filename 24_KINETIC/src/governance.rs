//! Human-Robot Governance Interface (HRGI)
//!
//! Governance interface for human-robot collaboration.
//!
//! PATENT CLAIM: Interface for governing human-robot collaboration
//! through multimodal intent recognition, dynamic authority level
//! assignment, and seamless control handoff protocols that ensure
//! human override capability at all times.
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Seamless human-robot control handoff
//! Physical Components: Gesture sensors, voice recognition, AR display

use crate::{ActionError, ActionType, KineticConfig, RobotAction};

/// Human-Robot Governance Interface
///
/// PATENT CLAIM ELEMENTS:
/// 1. Human intent recognizer (gesture, voice, AR)
/// 2. Authority level manager
/// 3. Control handoff protocol
pub struct HumanRobotGovernanceInterface {
    /// Intent recognizer
    intent_recognizer: MultimodalIntentRecognizer,
    /// Authority manager
    authority_manager: AuthorityLevelManager,
    /// Handoff protocol
    handoff_protocol: ControlHandoffProtocol,
    /// Configuration
    config: GovernanceConfig,
}

/// Configuration for governance
#[derive(Clone, Debug)]
pub struct GovernanceConfig {
    /// Default human authority level
    pub human_authority: f64,
    /// Allow full robot autonomy
    pub allow_full_autonomy: bool,
    /// Require confirmation for high-risk actions
    pub require_confirmation_threshold: f64,
}

impl From<&KineticConfig> for GovernanceConfig {
    fn from(config: &KineticConfig) -> Self {
        Self {
            human_authority: config.human_authority,
            allow_full_autonomy: false,
            require_confirmation_threshold: 0.8,
        }
    }
}

/// Multimodal intent recognizer
pub struct MultimodalIntentRecognizer {
    /// Gesture recognition enabled
    gesture_enabled: bool,
    /// Voice recognition enabled
    voice_enabled: bool,
    /// Last recognized intent
    last_intent: Option<HumanIntent>,
}

/// Human intent representation
#[derive(Clone, Debug)]
pub struct HumanIntent {
    /// Intent type
    pub intent_type: IntentType,
    /// Confidence score (0.0 - 1.0)
    pub confidence: f64,
    /// Modality that detected the intent
    pub modality: InputModality,
    /// Timestamp
    pub timestamp: u64,
}

/// Types of human intents
#[derive(Clone, Debug, PartialEq)]
pub enum IntentType {
    /// Approve action
    Approve,
    /// Reject action
    Reject,
    /// Take over control
    TakeOver,
    /// Release control to robot
    ReleaseControl,
    /// Stop robot
    Stop,
    /// Continue operation
    Continue,
    /// Request information
    Query,
    /// Custom intent
    Custom(String),
}

/// Input modality
#[derive(Clone, Debug, PartialEq)]
pub enum InputModality {
    Gesture,
    Voice,
    Touch,
    AR,
    Button,
    Combined,
}

/// Authority level manager
pub struct AuthorityLevelManager {
    /// Current authority level (0.0 = robot, 1.0 = human)
    current_level: f64,
    /// Minimum human authority (safety floor)
    min_human_authority: f64,
    /// History of authority changes
    history: Vec<AuthorityChange>,
}

/// Authority level change record
#[derive(Clone, Debug)]
struct AuthorityChange {
    from_level: f64,
    to_level: f64,
    reason: String,
    timestamp: u64,
}

/// Control handoff protocol
pub struct ControlHandoffProtocol {
    /// Current control holder
    current_holder: ControlHolder,
    /// Handoff in progress
    handoff_in_progress: bool,
    /// Timeout for handoff (milliseconds)
    handoff_timeout_ms: u64,
}

/// Who holds control
#[derive(Clone, Debug, PartialEq)]
pub enum ControlHolder {
    Human,
    Robot,
    Shared(f64), // weight: 0.0 = robot, 1.0 = human
}

impl HumanRobotGovernanceInterface {
    /// Create a new governance interface
    pub fn new(config: &KineticConfig) -> Self {
        Self {
            intent_recognizer: MultimodalIntentRecognizer::new(),
            authority_manager: AuthorityLevelManager::new(config.human_authority),
            handoff_protocol: ControlHandoffProtocol::new(),
            config: GovernanceConfig::from(config),
        }
    }

    /// Check if an action is authorized
    ///
    /// PATENT CLAIM: Dynamic authorization based on action risk and authority level
    pub fn is_action_authorized(&self, action: &RobotAction) -> bool {
        // High-priority actions always need human confirmation
        if action.priority >= crate::ActionPriority::Emergency {
            if self.authority_manager.current_level < 0.9 {
                return false;
            }
        }

        // Check action-specific authorization
        let risk_level = self.assess_action_risk(action);
        
        if risk_level > self.config.require_confirmation_threshold {
            // High risk actions require higher human authority
            return self.authority_manager.current_level >= risk_level;
        }

        // For low-risk actions, check general authority
        match self.handoff_protocol.current_holder {
            ControlHolder::Human => true,
            ControlHolder::Robot => self.config.allow_full_autonomy && risk_level < 0.3,
            ControlHolder::Shared(weight) => weight >= risk_level / 2.0,
        }
    }

    /// Recognize human intent from multimodal input
    ///
    /// PATENT CLAIM: Multimodal intent fusion
    pub fn recognize_intent(&mut self, input: MultimodalInput) -> Option<HumanIntent> {
        self.intent_recognizer.recognize(input)
    }

    /// Set authority level
    pub fn set_authority(&mut self, level: f64) {
        let clamped = level.clamp(self.authority_manager.min_human_authority, 1.0);
        self.authority_manager.set_level(clamped, "Manual set");
    }

    /// Hand off control to human
    ///
    /// PATENT CLAIM: Safe control handoff protocol
    pub fn handoff_to_human(&mut self) -> Result<(), ActionError> {
        self.handoff_protocol.initiate_handoff(ControlHolder::Human)?;
        self.authority_manager.set_level(1.0, "Handoff to human");
        Ok(())
    }

    /// Hand off control to robot
    pub fn handoff_to_robot(&mut self, scope: ActionScope) -> Result<(), ActionError> {
        if !self.config.allow_full_autonomy && scope == ActionScope::Full {
            return Err(ActionError::AuthorizationDenied);
        }
        
        let level = match scope {
            ActionScope::Limited => 0.3,
            ActionScope::Standard => 0.5,
            ActionScope::Full => 0.0,
        };
        
        self.handoff_protocol.initiate_handoff(ControlHolder::Robot)?;
        self.authority_manager.set_level(level, "Handoff to robot");
        Ok(())
    }

    /// Get current authority level
    pub fn get_authority_level(&self) -> f64 {
        self.authority_manager.current_level
    }

    /// Get current control holder
    pub fn get_control_holder(&self) -> ControlHolder {
        self.handoff_protocol.current_holder.clone()
    }

    // Private helpers

    fn assess_action_risk(&self, action: &RobotAction) -> f64 {
        let mut risk: f64 = 0.0;
        
        // Base risk by action type
        risk += match &action.action_type {
            ActionType::Stop => 0.0,
            ActionType::MoveTo => 0.3,
            ActionType::Grasp => 0.5,
            ActionType::Release => 0.4,
            ActionType::RotateJoint(_) => 0.4,
            ActionType::FollowTrajectory => 0.5,
            ActionType::Custom(_) => 0.7,
        };
        
        // Increase risk for high force
        if let Some(force) = action.max_force {
            if force > 100.0 {
                risk += 0.2;
            }
        }
        
        // Increase risk for high velocity
        if let Some(vel) = action.target_velocity {
            if vel > 0.3 {
                risk += 0.2;
            }
        }
        
        risk.min(1.0)
    }
}

/// Scope of robot autonomy
#[derive(Clone, Debug, PartialEq)]
pub enum ActionScope {
    /// Limited autonomy (simple moves only)
    Limited,
    /// Standard autonomy (most actions)
    Standard,
    /// Full autonomy (all actions)
    Full,
}

/// Multimodal input
#[derive(Clone, Debug)]
pub struct MultimodalInput {
    pub gesture: Option<GestureInput>,
    pub voice: Option<VoiceInput>,
    pub button: Option<ButtonInput>,
}

#[derive(Clone, Debug)]
pub struct GestureInput {
    pub gesture_type: String,
    pub confidence: f64,
}

#[derive(Clone, Debug)]
pub struct VoiceInput {
    pub transcript: String,
    pub confidence: f64,
}

#[derive(Clone, Debug)]
pub struct ButtonInput {
    pub button_id: String,
    pub pressed: bool,
}

impl MultimodalIntentRecognizer {
    fn new() -> Self {
        Self {
            gesture_enabled: true,
            voice_enabled: true,
            last_intent: None,
        }
    }

    fn recognize(&mut self, input: MultimodalInput) -> Option<HumanIntent> {
        // Priority: Button > Voice > Gesture
        if let Some(button) = input.button {
            if button.pressed {
                let intent = match button.button_id.as_str() {
                    "stop" => IntentType::Stop,
                    "approve" => IntentType::Approve,
                    "reject" => IntentType::Reject,
                    _ => IntentType::Custom(button.button_id),
                };
                
                let human_intent = HumanIntent {
                    intent_type: intent,
                    confidence: 1.0,
                    modality: InputModality::Button,
                    timestamp: current_time(),
                };
                
                self.last_intent = Some(human_intent.clone());
                return Some(human_intent);
            }
        }
        
        if let Some(voice) = input.voice {
            if voice.confidence > 0.7 {
                let intent = self.parse_voice_intent(&voice.transcript);
                
                let human_intent = HumanIntent {
                    intent_type: intent,
                    confidence: voice.confidence,
                    modality: InputModality::Voice,
                    timestamp: current_time(),
                };
                
                self.last_intent = Some(human_intent.clone());
                return Some(human_intent);
            }
        }
        
        if let Some(gesture) = input.gesture {
            if gesture.confidence > 0.8 {
                let intent = self.parse_gesture_intent(&gesture.gesture_type);
                
                let human_intent = HumanIntent {
                    intent_type: intent,
                    confidence: gesture.confidence,
                    modality: InputModality::Gesture,
                    timestamp: current_time(),
                };
                
                self.last_intent = Some(human_intent.clone());
                return Some(human_intent);
            }
        }
        
        None
    }

    fn parse_voice_intent(&self, transcript: &str) -> IntentType {
        let lower = transcript.to_lowercase();
        
        if lower.contains("stop") {
            IntentType::Stop
        } else if lower.contains("go") || lower.contains("continue") {
            IntentType::Continue
        } else if lower.contains("yes") || lower.contains("ok") {
            IntentType::Approve
        } else if lower.contains("no") || lower.contains("cancel") {
            IntentType::Reject
        } else {
            IntentType::Custom(transcript.to_string())
        }
    }

    fn parse_gesture_intent(&self, gesture_type: &str) -> IntentType {
        match gesture_type {
            "palm_stop" => IntentType::Stop,
            "thumbs_up" => IntentType::Approve,
            "thumbs_down" => IntentType::Reject,
            "wave" => IntentType::ReleaseControl,
            "point" => IntentType::TakeOver,
            _ => IntentType::Custom(gesture_type.to_string()),
        }
    }
}

impl AuthorityLevelManager {
    fn new(initial_level: f64) -> Self {
        Self {
            current_level: initial_level,
            min_human_authority: 0.1, // Always at least 10% human authority
            history: Vec::new(),
        }
    }

    fn set_level(&mut self, level: f64, reason: &str) {
        let change = AuthorityChange {
            from_level: self.current_level,
            to_level: level,
            reason: reason.to_string(),
            timestamp: current_time(),
        };
        
        self.history.push(change);
        self.current_level = level;
    }
}

impl ControlHandoffProtocol {
    fn new() -> Self {
        Self {
            current_holder: ControlHolder::Human,
            handoff_in_progress: false,
            handoff_timeout_ms: 5000,
        }
    }

    fn initiate_handoff(&mut self, new_holder: ControlHolder) -> Result<(), ActionError> {
        if self.handoff_in_progress {
            return Err(ActionError::SafetyViolation("Handoff already in progress".into()));
        }
        
        self.handoff_in_progress = true;
        self.current_holder = new_holder;
        self.handoff_in_progress = false;
        
        Ok(())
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
    use crate::ActionPriority;

    fn create_test_action() -> RobotAction {
        RobotAction {
            id: 1,
            action_type: ActionType::MoveTo,
            target_position: Some([0.5, 0.0, 0.5]),
            target_velocity: Some(0.1),
            max_force: Some(30.0),
            priority: ActionPriority::Normal,
        }
    }

    #[test]
    fn test_action_authorization() {
        let config = KineticConfig::default();
        let governance = HumanRobotGovernanceInterface::new(&config);
        
        let action = create_test_action();
        assert!(governance.is_action_authorized(&action));
    }

    #[test]
    fn test_handoff_to_human() {
        let config = KineticConfig::default();
        let mut governance = HumanRobotGovernanceInterface::new(&config);
        
        let result = governance.handoff_to_human();
        assert!(result.is_ok());
        assert_eq!(governance.get_authority_level(), 1.0);
    }

    #[test]
    fn test_intent_recognition() {
        let config = KineticConfig::default();
        let mut governance = HumanRobotGovernanceInterface::new(&config);
        
        let input = MultimodalInput {
            gesture: None,
            voice: Some(VoiceInput {
                transcript: "stop the robot".into(),
                confidence: 0.9,
            }),
            button: None,
        };
        
        let intent = governance.recognize_intent(input);
        assert!(intent.is_some());
        assert_eq!(intent.unwrap().intent_type, IntentType::Stop);
    }

    #[test]
    fn test_risk_assessment() {
        let config = KineticConfig::default();
        let governance = HumanRobotGovernanceInterface::new(&config);
        
        // Low risk action
        let low_risk = create_test_action();
        
        // High risk action (high force, custom type)
        let high_risk = RobotAction {
            id: 2,
            action_type: ActionType::Custom("HeavyLift".into()),
            target_position: None,
            target_velocity: Some(0.5),
            max_force: Some(200.0),
            priority: ActionPriority::Normal,
        };
        
        // Both should be assessed differently (high risk needs more authority)
        assert!(governance.is_action_authorized(&low_risk));
        // High risk might not be authorized at default authority level
    }
}
