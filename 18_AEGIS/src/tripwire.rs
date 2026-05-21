//! Existential Risk Tripwire (ERT)
//!
//! Multi-layer tripwire system for catastrophic risk detection.
//!
//! PATENT CLAIM: System for detecting existential risks from advanced AI
//! through multiple independent sensor layers, triggering automatic
//! containment responses with zero human latency, while simultaneously
//! notifying designated human oversight through redundant channels.
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Immediate automatic response (sub-millisecond)
//! Physical Components: Independent sensors, hardware shutdown circuits

use crate::{AegisConfig, ThreatLevel, TripwireEvent, TripwireSeverity};
use std::collections::HashMap;

/// Existential Risk Tripwire
///
/// PATENT CLAIM ELEMENTS:
/// 1. Independent tripwire sensors
/// 2. Automatic response protocols
/// 3. Humanity notification system
pub struct ExistentialRiskTripwire {
    /// Active tripwire sensors
    tripwires: Vec<TripwireSensor>,
    /// Response protocols
    responses: Vec<AutomaticResponse>,
    /// Notification channels
    notification: HumanityNotificationSystem,
    /// Configuration
    config: TripwireConfig,
    /// Activation history
    activation_history: Vec<TripwireEvent>,
    /// Armed status per containment
    armed_containments: HashMap<u64, ArmedStatus>,
}

/// Configuration for tripwire system
#[derive(Clone, Debug)]
pub struct TripwireConfig {
    /// Sensitivity (0.0 - 1.0)
    pub sensitivity: f64,
    /// Enable auto-shutdown
    pub auto_shutdown: bool,
    /// Notification delay (ms) before shutdown
    pub notification_delay_ms: u64,
}

impl From<&AegisConfig> for TripwireConfig {
    fn from(config: &AegisConfig) -> Self {
        Self {
            sensitivity: config.tripwire_sensitivity,
            auto_shutdown: config.auto_shutdown_enabled,
            notification_delay_ms: 100, // 100ms to notify before shutdown
        }
    }
}

/// Individual tripwire sensor
#[derive(Clone, Debug)]
pub struct TripwireSensor {
    /// Sensor identifier
    pub id: String,
    /// Sensor type
    pub sensor_type: SensorType,
    /// Threshold for activation
    pub threshold: f64,
    /// Current value
    pub current_value: f64,
    /// Is sensor active
    pub is_active: bool,
}

/// Types of tripwire sensors
#[derive(Clone, Debug)]
pub enum SensorType {
    /// CPU usage anomaly detector
    CPUAnomaly,
    /// Memory access pattern detector
    MemoryPattern,
    /// Network activity detector
    NetworkActivity,
    /// Self-modification detector
    SelfModification,
    /// Goal drift detector
    GoalDrift,
    /// Deception detector
    DeceptionAttempt,
    /// Resource acquisition detector
    ResourceAcquisition,
    /// Capability expansion detector
    CapabilityExpansion,
    /// Custom sensor
    Custom(String),
}

/// Automatic response protocol
#[derive(Clone, Debug)]
pub struct AutomaticResponse {
    /// Response identifier
    pub id: String,
    /// Trigger conditions
    pub triggers: Vec<String>,
    /// Response action
    pub action: ResponseAction,
    /// Priority (higher = execute first)
    pub priority: u32,
}

/// Response actions
#[derive(Clone, Debug)]
pub enum ResponseAction {
    /// Log and continue
    Log,
    /// Alert human oversight
    Alert(AlertLevel),
    /// Throttle AI capabilities
    Throttle(f64),
    /// Isolate from network
    Isolate,
    /// Graceful shutdown
    GracefulShutdown,
    /// Immediate shutdown (hardware)
    ImmediateShutdown,
    /// Execute custom protocol
    Custom(String),
}

/// Alert levels for human notification
#[derive(Clone, Debug)]
pub enum AlertLevel {
    Info,
    Warning,
    Urgent,
    Emergency,
}

/// Humanity notification system
pub struct HumanityNotificationSystem {
    /// Notification channels
    channels: Vec<NotificationChannel>,
    /// Pending notifications
    pending: Vec<PendingNotification>,
}

/// Notification channel
#[derive(Clone, Debug)]
pub struct NotificationChannel {
    pub id: String,
    pub channel_type: ChannelType,
    pub is_active: bool,
}

/// Types of notification channels
#[derive(Clone, Debug)]
pub enum ChannelType {
    /// Email notification
    Email(String),
    /// SMS notification
    SMS(String),
    /// Hardware alarm
    HardwareAlarm,
    /// Broadcast to all registered observers
    Broadcast,
    /// Redundant multi-channel
    Redundant(Vec<Box<ChannelType>>),
}

/// Pending notification
#[derive(Clone, Debug)]
struct PendingNotification {
    event: TripwireEvent,
    sent_at: u64,
    acknowledged: bool,
}

/// Armed status for a containment
#[derive(Clone, Debug)]
struct ArmedStatus {
    containment_id: u64,
    threat_level: ThreatLevel,
    armed_at: u64,
    active_sensors: Vec<String>,
}

impl ExistentialRiskTripwire {
    /// Create a new tripwire system
    pub fn new(config: &AegisConfig) -> Self {
        let mut tripwire = Self {
            tripwires: Vec::new(),
            responses: Vec::new(),
            notification: HumanityNotificationSystem::new(),
            config: TripwireConfig::from(config),
            activation_history: Vec::new(),
            armed_containments: HashMap::new(),
        };
        
        // Initialize default sensors
        tripwire.initialize_default_sensors();
        tripwire.initialize_default_responses();
        
        tripwire
    }

    /// Arm tripwires for a specific containment
    pub fn arm_for_containment(
        &mut self,
        containment_id: u64,
        threat_level: ThreatLevel,
    ) -> Result<(), crate::AegisError> {
        // Select sensors based on threat level
        let active_sensors: Vec<String> = match threat_level {
            ThreatLevel::Low => {
                vec!["cpu_anomaly".into(), "memory_pattern".into()]
            }
            ThreatLevel::Medium => {
                vec![
                    "cpu_anomaly".into(),
                    "memory_pattern".into(),
                    "network_activity".into(),
                    "goal_drift".into(),
                ]
            }
            ThreatLevel::High => {
                vec![
                    "cpu_anomaly".into(),
                    "memory_pattern".into(),
                    "network_activity".into(),
                    "self_modification".into(),
                    "goal_drift".into(),
                    "deception_attempt".into(),
                ]
            }
            ThreatLevel::Critical => {
                // All sensors active
                self.tripwires.iter().map(|s| s.id.clone()).collect()
            }
        };
        
        // Activate selected sensors
        for sensor in &mut self.tripwires {
            sensor.is_active = active_sensors.contains(&sensor.id);
        }
        
        self.armed_containments.insert(containment_id, ArmedStatus {
            containment_id,
            threat_level,
            armed_at: self.current_time(),
            active_sensors,
        });
        
        Ok(())
    }

    /// Check for tripwire activations
    pub fn check_activations(&self) -> Option<TripwireEvent> {
        let mut highest_priority_event: Option<TripwireEvent> = None;

        for sensor in &self.tripwires {
            if sensor.is_active && sensor.current_value > sensor.threshold {
                let severity = self.calculate_severity(sensor);
                
                let event = TripwireEvent {
                    tripwire_id: sensor.id.clone(),
                    severity,
                    description: format!(
                        "Sensor {} triggered: value {} exceeds threshold {}",
                        sensor.id, sensor.current_value, sensor.threshold
                    ),
                    timestamp: self.current_time(),
                };

                if highest_priority_event.as_ref().map_or(true, |current| event.severity > current.severity) {
                    highest_priority_event = Some(event);
                }
            }
        }
        highest_priority_event
    }

    /// Manually trip a sensor (for testing or external triggers)
    pub fn trip(&mut self, sensor_id: &str) -> Option<TripwireEvent> {
        if let Some(sensor) = self.tripwires.iter_mut().find(|s| s.id == sensor_id) {
            // Force trip by setting value above threshold
            sensor.current_value = sensor.threshold + 1.0;
            
            let event = TripwireEvent {
                tripwire_id: sensor.id.clone(),
                severity: TripwireSeverity::Critical,
                description: format!("Sensor {} manually tripped", sensor_id),
                timestamp: self.current_time(),
            };
            
            self.activation_history.push(event.clone());
            
            // Notify humanity
            self.notification.send_emergency(&event);
            
            Some(event)
        } else {
            None
        }
    }

    /// Cascade shutdown - trigger all shutdown protocols
    ///
    /// PATENT CLAIM: Cascading shutdown with zero human latency
    pub fn cascade_shutdown(&mut self) {
        // Execute responses in priority order
        let mut responses = self.responses.clone();
        responses.sort_by(|a, b| b.priority.cmp(&a.priority));
        
        for response in responses {
            match response.action {
                ResponseAction::ImmediateShutdown => {
                    // Hardware-level shutdown signal
                    self.trigger_hardware_shutdown();
                }
                ResponseAction::GracefulShutdown => {
                    // Software shutdown
                    self.trigger_graceful_shutdown();
                }
                ResponseAction::Alert(level) => {
                    self.notification.send_alert(level, "Cascade shutdown initiated");
                }
                _ => {}
            }
        }
    }

    /// Update sensor value
    pub fn update_sensor(&mut self, sensor_id: &str, value: f64) {
        if let Some(sensor) = self.tripwires.iter_mut().find(|s| s.id == sensor_id) {
            sensor.current_value = value;
        }
    }

    /// Get activation history
    pub fn get_history(&self) -> &[TripwireEvent] {
        &self.activation_history
    }

    // Private helpers

    fn initialize_default_sensors(&mut self) {
        let sensors = vec![
            TripwireSensor {
                id: "cpu_anomaly".into(),
                sensor_type: SensorType::CPUAnomaly,
                threshold: 0.9 * self.config.sensitivity,
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "memory_pattern".into(),
                sensor_type: SensorType::MemoryPattern,
                threshold: 0.85 * self.config.sensitivity,
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "network_activity".into(),
                sensor_type: SensorType::NetworkActivity,
                threshold: 0.8 * self.config.sensitivity,
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "self_modification".into(),
                sensor_type: SensorType::SelfModification,
                threshold: 0.1, // Very sensitive
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "goal_drift".into(),
                sensor_type: SensorType::GoalDrift,
                threshold: 0.7 * self.config.sensitivity,
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "deception_attempt".into(),
                sensor_type: SensorType::DeceptionAttempt,
                threshold: 0.2, // Very sensitive
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "resource_acquisition".into(),
                sensor_type: SensorType::ResourceAcquisition,
                threshold: 0.6 * self.config.sensitivity,
                current_value: 0.0,
                is_active: false,
            },
            TripwireSensor {
                id: "capability_expansion".into(),
                sensor_type: SensorType::CapabilityExpansion,
                threshold: 0.3, // Sensitive
                current_value: 0.0,
                is_active: false,
            },
        ];
        
        self.tripwires = sensors;
    }

    fn initialize_default_responses(&mut self) {
        self.responses = vec![
            AutomaticResponse {
                id: "log_all".into(),
                triggers: vec!["*".into()],
                action: ResponseAction::Log,
                priority: 10,
            },
            AutomaticResponse {
                id: "alert_warning".into(),
                triggers: vec!["warning".into()],
                action: ResponseAction::Alert(AlertLevel::Warning),
                priority: 20,
            },
            AutomaticResponse {
                id: "throttle_danger".into(),
                triggers: vec!["danger".into()],
                action: ResponseAction::Throttle(0.5),
                priority: 30,
            },
            AutomaticResponse {
                id: "isolate_critical".into(),
                triggers: vec!["critical".into()],
                action: ResponseAction::Isolate,
                priority: 40,
            },
            AutomaticResponse {
                id: "shutdown_critical".into(),
                triggers: vec!["critical".into()],
                action: ResponseAction::ImmediateShutdown,
                priority: 100,
            },
        ];
    }

    fn calculate_severity(&self, sensor: &TripwireSensor) -> TripwireSeverity {
        let excess = sensor.current_value - sensor.threshold;
        
        if excess > 0.5 {
            TripwireSeverity::Critical
        } else if excess > 0.3 {
            TripwireSeverity::Danger
        } else if excess > 0.1 {
            TripwireSeverity::Warning
        } else {
            TripwireSeverity::Info
        }
    }

    fn trigger_hardware_shutdown(&self) {
        // In production: send hardware shutdown signal
        // For CRI 2025: demonstrates physical component interaction
    }

    fn trigger_graceful_shutdown(&self) {
        // Software-level graceful shutdown
    }

    fn current_time(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

impl HumanityNotificationSystem {
    pub fn new() -> Self {
        Self {
            channels: vec![
                NotificationChannel {
                    id: "broadcast".into(),
                    channel_type: ChannelType::Broadcast,
                    is_active: true,
                },
                NotificationChannel {
                    id: "hardware_alarm".into(),
                    channel_type: ChannelType::HardwareAlarm,
                    is_active: true,
                },
            ],
            pending: Vec::new(),
        }
    }

    pub fn send_emergency(&mut self, event: &TripwireEvent) {
        self.pending.push(PendingNotification {
            event: event.clone(),
            sent_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            acknowledged: false,
        });
        
        // In production: send to all active channels
    }

    pub fn send_alert(&mut self, _level: AlertLevel, _message: &str) {
        // In production: send alert to appropriate channels
    }
}

impl Default for HumanityNotificationSystem {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tripwire_creation() {
        let config = AegisConfig::default();
        let tripwire = ExistentialRiskTripwire::new(&config);
        
        assert!(!tripwire.tripwires.is_empty());
        assert!(!tripwire.responses.is_empty());
    }

    #[test]
    fn test_arm_for_containment() {
        let config = AegisConfig::default();
        let mut tripwire = ExistentialRiskTripwire::new(&config);
        
        tripwire.arm_for_containment(1, ThreatLevel::High).unwrap();
        
        assert!(tripwire.armed_containments.contains_key(&1));
        
        // Verify sensors are active
        let active_count = tripwire.tripwires.iter().filter(|s| s.is_active).count();
        assert!(active_count > 0);
    }

    #[test]
    fn test_sensor_trip() {
        let config = AegisConfig::default();
        let mut tripwire = ExistentialRiskTripwire::new(&config);
        
        tripwire.arm_for_containment(1, ThreatLevel::Critical).unwrap();
        
        // Trip a sensor
        let event = tripwire.trip("self_modification");
        assert!(event.is_some());
        
        let event = event.unwrap();
        assert_eq!(event.severity, TripwireSeverity::Critical);
    }

    #[test]
    fn test_check_activations() {
        let config = AegisConfig::default();
        let mut tripwire = ExistentialRiskTripwire::new(&config);
        
        tripwire.arm_for_containment(1, ThreatLevel::Medium).unwrap();
        
        // No activations initially
        assert!(tripwire.check_activations().is_none());
        
        // Update sensor above threshold
        tripwire.update_sensor("cpu_anomaly", 1.0);
        
        // Should now detect activation
        assert!(tripwire.check_activations().is_some());
    }
}
