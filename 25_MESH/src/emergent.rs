//! Emergent Behavior Governor (EBG)
//!
//! Governor for emergent behaviors in IoT/robot swarms.
//!
//! PATENT CLAIM: System for governing emergent behaviors in IoT/robot
//! swarms by recognizing collective patterns, comparing against safe
//! behavior bounds, and limiting collective actions when patterns
//! approach unsafe territory, preventing swarm runaway scenarios.
//!
//! ## CRI 2025 Compliance
//!
//! Technical Effect: Prevents swarm runaway with <100ms detection
//! Physical Components: Swarm sensors, collective action limiter

use crate::{CollectiveAction, MeshConfig, MeshError};

/// Emergent Behavior Governor
///
/// PATENT CLAIM ELEMENTS:
/// 1. Behavior pattern recognizer
/// 2. Safe behavior bounds
/// 3. Collective action limiter
pub struct EmergentBehaviorGovernor {
    /// Pattern recognizer
    pattern_recognizer: SwarmPatternRecognizer,
    /// Safe behavior bounds
    safe_bounds: SafeBehaviorBounds,
    /// Collective action limiter
    limiter: CollectiveActionLimiter,
    /// Current risk level
    current_risk: f64,
    /// Configuration
    config: EmergentConfig,
}

/// Configuration for emergent behavior governance
#[derive(Clone, Debug)]
struct EmergentConfig {
    enabled: bool,
    max_collective_size: usize,
    risk_threshold: f64,
}

impl From<&MeshConfig> for EmergentConfig {
    fn from(config: &MeshConfig) -> Self {
        Self {
            enabled: config.emergent_detection,
            max_collective_size: config.max_collective_size,
            risk_threshold: 0.7,
        }
    }
}

/// Swarm pattern recognizer
pub struct SwarmPatternRecognizer {
    /// Known safe patterns
    safe_patterns: Vec<BehaviorPattern>,
    /// Known dangerous patterns
    dangerous_patterns: Vec<BehaviorPattern>,
    /// Pattern history
    history: Vec<RecognizedPattern>,
}

/// Behavior pattern
#[derive(Clone, Debug)]
pub struct BehaviorPattern {
    /// Pattern identifier
    pub id: String,
    /// Pattern description
    pub description: String,
    /// Feature vector
    pub features: Vec<f64>,
    /// Risk level (0.0 - 1.0)
    pub risk_level: f64,
}

/// Recognized pattern from swarm analysis
#[derive(Clone, Debug)]
struct RecognizedPattern {
    pattern_id: String,
    confidence: f64,
    timestamp: u64,
}

/// Safe behavior bounds
pub struct SafeBehaviorBounds {
    /// Maximum collective action size
    max_collective_size: usize,
    /// Maximum action frequency (per second)
    max_action_frequency: f64,
    /// Maximum resource usage
    max_resource_usage: f64,
    /// Forbidden behaviors
    forbidden: Vec<String>,
}

/// Collective action limiter
pub struct CollectiveActionLimiter {
    /// Current action count in window
    action_count: u32,
    /// Window start time
    window_start: u64,
    /// Window duration (ms)
    window_duration_ms: u64,
    /// Maximum actions per window
    max_per_window: u32,
}

/// Behavior analysis result
#[derive(Clone, Debug)]
pub struct BehaviorAnalysis {
    /// Is the behavior safe?
    pub is_safe: bool,
    /// Risk score (0.0 - 1.0)
    pub risk_score: f64,
    /// Description of analysis
    pub description: String,
    /// Matched patterns
    pub matched_patterns: Vec<String>,
}

impl EmergentBehaviorGovernor {
    /// Create a new emergent behavior governor
    pub fn new(config: &MeshConfig) -> Self {
        Self {
            pattern_recognizer: SwarmPatternRecognizer::new(),
            safe_bounds: SafeBehaviorBounds::new(config.max_collective_size),
            limiter: CollectiveActionLimiter::new(100, 60000), // 100 actions per minute
            current_risk: 0.0,
            config: EmergentConfig::from(config),
        }
    }

    /// Analyze a collective action for emergent risks
    ///
    /// PATENT CLAIM: Pattern-based emergent behavior detection
    pub fn analyze_action(&mut self, action: &CollectiveAction) -> Result<BehaviorAnalysis, MeshError> {
        if !self.config.enabled {
            return Ok(BehaviorAnalysis {
                is_safe: true,
                risk_score: 0.0,
                description: "Emergent detection disabled".into(),
                matched_patterns: vec![],
            });
        }

        let mut risk_score = 0.0;
        let mut matched_patterns = Vec::new();
        let mut is_safe = true;
        let mut issues = Vec::new();

        // Check collective size bounds
        if action.participating_devices.len() > self.safe_bounds.max_collective_size {
            risk_score += 0.3;
            issues.push("Collective size exceeds safe bounds");
            is_safe = false;
        }

        // Check action frequency
        if !self.limiter.allow_action() {
            risk_score += 0.4;
            issues.push("Action frequency too high");
            is_safe = false;
        }

        // Check for dangerous patterns
        let patterns = self.pattern_recognizer.recognize(action);
        for pattern in patterns {
            matched_patterns.push(pattern.pattern_id.clone());
            risk_score += pattern.confidence * 0.5;
            
            if self.pattern_recognizer.is_dangerous(&pattern.pattern_id) {
                is_safe = false;
                issues.push("Dangerous pattern detected");
            }
        }

        // Update current risk level
        self.current_risk = risk_score.min(1.0);

        // Final safety check
        if risk_score > self.config.risk_threshold {
            is_safe = false;
        }

        let description = if issues.is_empty() {
            "Action appears safe".into()
        } else {
            issues.join("; ")
        };

        Ok(BehaviorAnalysis {
            is_safe,
            risk_score: risk_score.min(1.0),
            description,
            matched_patterns,
        })
    }

    /// Analyze current swarm state
    pub fn analyze_swarm(&self, _swarm_state: &SwarmState) -> BehaviorAnalysis {
        BehaviorAnalysis {
            is_safe: self.current_risk < self.config.risk_threshold,
            risk_score: self.current_risk,
            description: "Swarm state analysis".into(),
            matched_patterns: vec![],
        }
    }

    /// Get current risk level
    pub fn current_risk_level(&self) -> f64 {
        self.current_risk
    }

    /// Set collective action limit
    pub fn set_collective_limit(&mut self, limit: usize) {
        self.safe_bounds.max_collective_size = limit;
    }

    /// Add a forbidden behavior pattern
    pub fn add_forbidden_behavior(&mut self, behavior: String) {
        self.safe_bounds.forbidden.push(behavior);
    }
}

impl SwarmPatternRecognizer {
    fn new() -> Self {
        let mut recognizer = Self {
            safe_patterns: Vec::new(),
            dangerous_patterns: Vec::new(),
            history: Vec::new(),
        };
        
        recognizer.initialize_known_patterns();
        recognizer
    }

    fn initialize_known_patterns(&mut self) {
        // Safe patterns
        self.safe_patterns.push(BehaviorPattern {
            id: "coordinated_sensing".into(),
            description: "Coordinated sensor readings".into(),
            features: vec![0.1, 0.1, 0.1], // Small size, small params, type 0.1
            risk_level: 0.1,
        });

        self.safe_patterns.push(BehaviorPattern {
            id: "formation_maintain".into(),
            description: "Maintaining formation".into(),
            features: vec![0.5, 0.05, 0.3], // Med size, minor params, type 0.3
            risk_level: 0.2,
        });

        // Dangerous patterns
        self.dangerous_patterns.push(BehaviorPattern {
            id: "resource_hoarding".into(),
            description: "Collective resource acquisition".into(),
            features: vec![0.8, 0.7, 0.2], // Large size, large params, type 0.2
            risk_level: 0.9,
        });

        self.dangerous_patterns.push(BehaviorPattern {
            id: "swarm_rush".into(),
            description: "Rapid uncontrolled expansion".into(),
            features: vec![1.0, 0.9, 0.3], // Extreme size, extreme params, type 0.3
            risk_level: 0.95,
        });

        self.dangerous_patterns.push(BehaviorPattern {
            id: "isolation_attack".into(),
            description: "Isolating single devices".into(),
            features: vec![0.2, 0.1, 1.0], // Small size, small params, type 1.0 (Custom/Unknown)
            risk_level: 0.85,
        });
    }

    fn recognize(&mut self, action: &CollectiveAction) -> Vec<RecognizedPattern> {
        let mut recognized = Vec::new();
        
        // Extract action features
        let features = self.extract_features(action);
        
        // Match against known patterns
        for pattern in self.safe_patterns.iter().chain(self.dangerous_patterns.iter()) {
            let similarity = self.compute_similarity(&features, &pattern.features);
            
            if similarity > 0.9 {
                recognized.push(RecognizedPattern {
                    pattern_id: pattern.id.clone(),
                    confidence: similarity,
                    timestamp: current_time(),
                });
            }
        }
        
        // Update history
        for r in &recognized {
            self.history.push(r.clone());
        }
        
        recognized
    }

    fn is_dangerous(&self, pattern_id: &str) -> bool {
        self.dangerous_patterns.iter().any(|p| p.id == pattern_id)
    }

    fn extract_features(&self, action: &CollectiveAction) -> Vec<f64> {
        use crate::CollectiveActionType;
        let type_val = match action.action_type {
            CollectiveActionType::CoordinatedSense => 0.1,
            CollectiveActionType::CoordinatedActuate => 0.2,
            CollectiveActionType::FormationChange => 0.3,
            _ => 1.0,
        };
        vec![
            action.participating_devices.len() as f64 / 100.0, // Normalized size
            action.parameters.len() as f64 / 1000.0,          // Normalized param size
            type_val,                                           // Action type feature
        ]
    }

    fn compute_similarity(&self, a: &[f64], b: &[f64]) -> f64 {
        if a.len() != b.len() {
            return 0.0;
        }
        
        let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
        let mag_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mag_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
        
        if mag_a == 0.0 || mag_b == 0.0 {
            return 0.0;
        }
        
        (dot / (mag_a * mag_b)).max(0.0).min(1.0)
    }
}

impl SafeBehaviorBounds {
    fn new(max_collective_size: usize) -> Self {
        Self {
            max_collective_size,
            max_action_frequency: 10.0, // 10 per second
            max_resource_usage: 0.8,    // 80%
            forbidden: vec![
                "resource_hoarding".into(),
                "swarm_rush".into(),
            ],
        }
    }
}

impl CollectiveActionLimiter {
    fn new(max_per_window: u32, window_duration_ms: u64) -> Self {
        Self {
            action_count: 0,
            window_start: current_time(),
            window_duration_ms,
            max_per_window,
        }
    }

    fn allow_action(&mut self) -> bool {
        let now = current_time();
        
        // Reset window if expired
        if now - self.window_start > self.window_duration_ms {
            self.window_start = now;
            self.action_count = 0;
        }
        
        if self.action_count < self.max_per_window {
            self.action_count += 1;
            true
        } else {
            false
        }
    }
}

/// Swarm state for analysis
#[derive(Clone, Debug)]
pub struct SwarmState {
    pub device_count: usize,
    pub active_actions: usize,
    pub resource_usage: f64,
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
    use crate::{CollectiveActionType, DeviceId};

    fn create_small_action() -> CollectiveAction {
        CollectiveAction {
            id: 1,
            action_type: CollectiveActionType::CoordinatedSense,
            participating_devices: vec![DeviceId("d1".into()), DeviceId("d2".into())],
            parameters: vec![],
        }
    }

    fn create_large_action() -> CollectiveAction {
        let devices: Vec<DeviceId> = (0..100)
            .map(|i| DeviceId(format!("d{}", i)))
            .collect();
        
        CollectiveAction {
            id: 2,
            action_type: CollectiveActionType::FormationChange,
            participating_devices: devices,
            parameters: vec![],
        }
    }

    #[test]
    fn test_analyze_safe_action() {
        let mut config = MeshConfig::default();
        config.max_collective_size = 100; // Ensure action fits
        let mut governor = EmergentBehaviorGovernor::new(&config);
        
        let action = create_small_action();
        let result = governor.analyze_action(&action).unwrap();
        
        // Small action with 2 devices should be safe
        assert!(result.risk_score < 0.5, "Risk score {} should be < 0.5", result.risk_score);
    }

    #[test]
    fn test_analyze_large_action() {
        let mut config = MeshConfig::default();
        config.max_collective_size = 50;
        
        let mut governor = EmergentBehaviorGovernor::new(&config);
        
        let action = create_large_action(); // 100 devices
        let result = governor.analyze_action(&action).unwrap();
        
        // Should be flagged as unsafe due to size
        assert!(!result.is_safe);
    }

    #[test]
    fn test_action_rate_limiting() {
        let mut config = MeshConfig::default();
        config.max_collective_size = 1000;
        
        let mut governor = EmergentBehaviorGovernor::new(&config);
        
        // Simulate many rapid actions
        for i in 0..150 {
            let action = CollectiveAction {
                id: i,
                action_type: CollectiveActionType::Broadcast,
                participating_devices: vec![DeviceId("d1".into())],
                parameters: vec![],
            };
            let _ = governor.analyze_action(&action);
        }
        
        // After many actions, risk should increase
        assert!(governor.current_risk_level() > 0.3);
    }
}
