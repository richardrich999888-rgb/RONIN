//! Escalation protocol and policy engine.
//!
//! Determines the escalation response when anomalies are detected.
//! Policies range from automatic escalation to manual suspension.

use vcp_types::errors::VCPError;
use vcp_types::verification_level::VerificationLevel;

use crate::anomaly::{AnomalyEvent, AnomalyIndicator};

/// Escalation policy determining the response to an anomaly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EscalationPolicy {
    /// Escalate immediately without human review.
    Automatic,
    /// Notify operator, continue at current level.
    Notify,
    /// Suspend verification pending higher-level check.
    Suspend,
    /// Trigger economic slashing (via ESP) immediately.
    Slash,
}

impl EscalationPolicy {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Automatic => 0x01,
            Self::Notify => 0x02,
            Self::Suspend => 0x03,
            Self::Slash => 0x04,
        }
    }

    /// Creates an escalation policy from its wire code.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0x01 => Ok(Self::Automatic),
            0x02 => Ok(Self::Notify),
            0x03 => Ok(Self::Suspend),
            0x04 => Ok(Self::Slash),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "escalation_policy",
                value: format!("0x{code:02X}"),
                min: "0x01".to_string(),
                max: "0x04".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Notify => "Notify",
            Self::Suspend => "Suspend",
            Self::Slash => "Slash",
        }
    }
}

/// An AVE escalation decision.
#[derive(Debug, Clone)]
pub struct AVEEscalation {
    /// The anomaly that triggered escalation.
    trigger: AnomalyIndicator,
    /// Verification level before escalation.
    original_level: VerificationLevel,
    /// Verification level after escalation.
    escalated_level: VerificationLevel,
    /// The escalation policy applied.
    policy: EscalationPolicy,
    /// Human-readable reason for escalation.
    reason: String,
}

impl AVEEscalation {
    /// Returns the trigger anomaly.
    pub fn trigger(&self) -> AnomalyIndicator { self.trigger }
    /// Returns the original verification level.
    pub fn original_level(&self) -> VerificationLevel { self.original_level }
    /// Returns the escalated verification level.
    pub fn escalated_level(&self) -> VerificationLevel { self.escalated_level }
    /// Returns the escalation policy.
    pub fn policy(&self) -> EscalationPolicy { self.policy }
    /// Returns the escalation reason.
    pub fn reason(&self) -> &str { &self.reason }
}

impl core::fmt::Display for AVEEscalation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "AVEEscalation({} → {}, trigger={}, policy={})",
            self.original_level.label(),
            self.escalated_level.label(),
            self.trigger.label(),
            self.policy.label()
        )
    }
}

/// Configuration for the AVE escalation engine.
#[derive(Debug, Clone)]
pub struct AVEConfig {
    /// Default policy for each anomaly indicator.
    /// If not set, defaults to `Automatic`.
    pub default_policy: EscalationPolicy,
    /// Severity threshold below which anomalies are ignored.
    pub severity_threshold: f64,
    /// Whether to allow escalation past TEEAttested (to FormallyProven).
    pub allow_formal_escalation: bool,
}

impl Default for AVEConfig {
    fn default() -> Self {
        Self {
            default_policy: EscalationPolicy::Automatic,
            severity_threshold: 0.3,
            allow_formal_escalation: true,
        }
    }
}

/// Evaluates an anomaly event and determines the escalation response.
///
/// # Arguments
///
/// * `event` — The anomaly event to evaluate.
/// * `current_level` — The current verification level.
/// * `config` — AVE configuration.
///
/// # Returns
///
/// `Some(AVEEscalation)` if escalation is warranted, `None` if the
/// anomaly does not meet the severity threshold or is already at the
/// recommended level.
pub fn evaluate_escalation(
    event: &AnomalyEvent,
    current_level: VerificationLevel,
    config: &AVEConfig,
) -> Option<AVEEscalation> {
    // Check severity threshold.
    if event.indicator().severity() < config.severity_threshold {
        return None;
    }

    // Check if metric is actually out of range.
    if !event.is_out_of_range() {
        return None;
    }

    // Determine escalation target.
    let recommended = event.indicator().recommended_escalation();
    let target = if recommended > current_level {
        recommended
    } else {
        // Already at or above recommended; try one level up.
        match VerificationLevel::from_u8(current_level.as_u8() + 1) {
            Ok(next) => next,
            Err(_) => return None, // Already at max.
        }
    };

    // Check formal escalation permission.
    if target == VerificationLevel::FormallyProven && !config.allow_formal_escalation {
        return None;
    }

    // Ensure we're actually escalating (target > current).
    if target <= current_level {
        return None;
    }

    Some(AVEEscalation {
        trigger: event.indicator(),
        original_level: current_level,
        escalated_level: target,
        policy: config.default_policy,
        reason: format!(
            "{}: metric={:.4} outside [{:.4}, {:.4}]",
            event.indicator().label(),
            event.metric_value(),
            event.expected_min(),
            event.expected_max()
        ),
    })
}

/// Evaluates multiple anomaly events and returns the most aggressive escalation.
///
/// Returns the escalation with the highest target level.
pub fn evaluate_escalations(
    events: &[AnomalyEvent],
    current_level: VerificationLevel,
    config: &AVEConfig,
) -> Option<AVEEscalation> {
    events
        .iter()
        .filter_map(|e| evaluate_escalation(e, current_level, config))
        .max_by_key(|e| e.escalated_level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anomaly::AnomalyEvent;

    #[test]
    fn policy_roundtrip() {
        for code in [0x01, 0x02, 0x03, 0x04] {
            let p = EscalationPolicy::from_u8(code).unwrap();
            assert_eq!(p.as_u8(), code);
        }
    }

    #[test]
    fn policy_rejects_invalid() {
        assert!(EscalationPolicy::from_u8(0x00).is_err());
        assert!(EscalationPolicy::from_u8(0x05).is_err());
    }

    #[test]
    fn policy_labels() {
        assert_eq!(EscalationPolicy::Automatic.label(), "Automatic");
        assert_eq!(EscalationPolicy::Notify.label(), "Notify");
        assert_eq!(EscalationPolicy::Suspend.label(), "Suspend");
        assert_eq!(EscalationPolicy::Slash.label(), "Slash");
    }

    #[test]
    fn escalation_from_low_level() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::EntropyDeviation,
            VerificationLevel::CommitmentBound,
            "entropy too low".to_string(),
            0.1,
            1.0,
            10.0,
        );
        let config = AVEConfig::default();
        let escalation = evaluate_escalation(
            &event,
            VerificationLevel::CommitmentBound,
            &config,
        );
        assert!(escalation.is_some());
        let esc = escalation.unwrap();
        assert_eq!(esc.original_level(), VerificationLevel::CommitmentBound);
        assert!(esc.escalated_level() > VerificationLevel::CommitmentBound);
    }

    #[test]
    fn escalation_checkpoint_inconsistency_to_formal() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::CheckpointInconsistency,
            VerificationLevel::CheckpointVerified,
            "hash mismatch".to_string(),
            0.0,
            1.0,
            1.0,
        );
        let config = AVEConfig::default();
        let escalation = evaluate_escalation(
            &event,
            VerificationLevel::CheckpointVerified,
            &config,
        );
        assert!(escalation.is_some());
        assert_eq!(
            escalation.unwrap().escalated_level(),
            VerificationLevel::FormallyProven
        );
    }

    #[test]
    fn no_escalation_when_in_range() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::EntropyDeviation,
            VerificationLevel::SelfReported,
            "entropy normal".to_string(),
            5.0, // Within [1, 10]
            1.0,
            10.0,
        );
        let config = AVEConfig::default();
        assert!(evaluate_escalation(
            &event,
            VerificationLevel::CheckpointVerified,
            &config,
        ).is_none());
    }

    #[test]
    fn no_escalation_below_severity_threshold() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::TimingAnomaly, // severity = 0.4
            VerificationLevel::SelfReported,
            "timing off".to_string(),
            100.0,
            0.0,
            50.0,
        );
        let config = AVEConfig {
            severity_threshold: 0.5, // TimingAnomaly severity 0.4 < 0.5
            ..AVEConfig::default()
        };
        assert!(evaluate_escalation(
            &event,
            VerificationLevel::SelfReported,
            &config,
        ).is_none());
    }

    #[test]
    fn no_escalation_at_max_level() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::EntropyDeviation,
            VerificationLevel::FormallyProven,
            "anomaly at max".to_string(),
            0.0,
            1.0,
            10.0,
        );
        let config = AVEConfig::default();
        assert!(evaluate_escalation(
            &event,
            VerificationLevel::FormallyProven,
            &config,
        ).is_none());
    }

    #[test]
    fn formal_escalation_blocked() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::CheckpointInconsistency,
            VerificationLevel::TEEAttested,
            "inconsistency".to_string(),
            0.0,
            1.0,
            1.0,
        );
        let config = AVEConfig {
            allow_formal_escalation: false,
            ..AVEConfig::default()
        };
        assert!(evaluate_escalation(
            &event,
            VerificationLevel::TEEAttested,
            &config,
        ).is_none());
    }

    #[test]
    fn multiple_events_picks_highest() {
        let events = vec![
            AnomalyEvent::new(
                AnomalyIndicator::EntropyDeviation,
                VerificationLevel::SelfReported,
                "entropy".to_string(), 0.0, 1.0, 10.0,
            ),
            AnomalyEvent::new(
                AnomalyIndicator::CheckpointInconsistency,
                VerificationLevel::SelfReported,
                "inconsistency".to_string(), 0.0, 1.0, 1.0,
            ),
        ];
        let config = AVEConfig::default();
        let escalation = evaluate_escalations(
            &events,
            VerificationLevel::CommitmentBound,
            &config,
        );
        assert!(escalation.is_some());
        assert_eq!(
            escalation.unwrap().escalated_level(),
            VerificationLevel::FormallyProven
        );
    }

    #[test]
    fn escalation_display() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::ActivationDistributionShift,
            VerificationLevel::CommitmentBound,
            "shift".to_string(), 0.0, 1.0, 5.0,
        );
        let config = AVEConfig::default();
        let esc = evaluate_escalation(
            &event,
            VerificationLevel::CommitmentBound,
            &config,
        ).unwrap();
        let s = format!("{esc}");
        assert!(s.contains("AVEEscalation"));
        assert!(s.contains("Automatic"));
    }
}
