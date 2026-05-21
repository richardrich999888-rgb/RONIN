//! Anomaly indicator types for AVE escalation triggers.
//!
//! Each anomaly type has an associated detection method and a
//! recommended escalation target (the level to escalate to).

use vcp_types::errors::VCPError;
use vcp_types::verification_level::VerificationLevel;

/// Types of anomalies that can trigger verification escalation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnomalyIndicator {
    /// Per-step entropy outside expected bounds.
    /// Escalation: Checkpoint → Full Trace.
    EntropyDeviation,
    /// CognoPrint distance above threshold.
    /// Escalation: CognoPrint → Checkpoint.
    ActivationDistributionShift,
    /// Execution time inconsistent with model complexity.
    /// Escalation: Attestation → Checkpoint.
    TimingAnomaly,
    /// State hash mismatch on spot-check.
    /// Escalation: Checkpoint → zkML.
    CheckpointInconsistency,
    /// Temporal anchor verification failed.
    /// Escalation: Any → Full Trace + manual review.
    TemporalAnchorFailure,
}

impl AnomalyIndicator {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::EntropyDeviation => 0x01,
            Self::ActivationDistributionShift => 0x02,
            Self::TimingAnomaly => 0x03,
            Self::CheckpointInconsistency => 0x04,
            Self::TemporalAnchorFailure => 0x05,
        }
    }

    /// Creates an anomaly indicator from its wire code.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0x01 => Ok(Self::EntropyDeviation),
            0x02 => Ok(Self::ActivationDistributionShift),
            0x03 => Ok(Self::TimingAnomaly),
            0x04 => Ok(Self::CheckpointInconsistency),
            0x05 => Ok(Self::TemporalAnchorFailure),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "anomaly_indicator",
                value: format!("0x{code:02X}"),
                min: "0x01".to_string(),
                max: "0x05".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::EntropyDeviation => "EntropyDeviation",
            Self::ActivationDistributionShift => "ActivationDistributionShift",
            Self::TimingAnomaly => "TimingAnomaly",
            Self::CheckpointInconsistency => "CheckpointInconsistency",
            Self::TemporalAnchorFailure => "TemporalAnchorFailure",
        }
    }

    /// Returns the recommended escalation target for this anomaly.
    ///
    /// This is the minimum verification level that should be applied
    /// when this anomaly is detected.
    pub fn recommended_escalation(self) -> VerificationLevel {
        match self {
            Self::EntropyDeviation => VerificationLevel::CheckpointVerified,
            Self::ActivationDistributionShift => VerificationLevel::CheckpointVerified,
            Self::TimingAnomaly => VerificationLevel::CheckpointVerified,
            Self::CheckpointInconsistency => VerificationLevel::FormallyProven,
            Self::TemporalAnchorFailure => VerificationLevel::FormallyProven,
        }
    }

    /// Returns the severity weight (0.0 to 1.0).
    ///
    /// Higher severity anomalies should trigger more aggressive escalation.
    pub fn severity(self) -> f64 {
        match self {
            Self::EntropyDeviation => 0.5,
            Self::ActivationDistributionShift => 0.6,
            Self::TimingAnomaly => 0.4,
            Self::CheckpointInconsistency => 0.8,
            Self::TemporalAnchorFailure => 1.0,
        }
    }
}

/// An anomaly detection event with evidence.
#[derive(Debug, Clone)]
pub struct AnomalyEvent {
    /// The type of anomaly detected.
    indicator: AnomalyIndicator,
    /// The verification level at which the anomaly was detected.
    detected_at_level: VerificationLevel,
    /// A description of the evidence.
    evidence_description: String,
    /// Numerical metric associated with the anomaly (e.g., distance, deviation).
    metric_value: f64,
    /// Expected range for the metric (lower bound).
    expected_min: f64,
    /// Expected range for the metric (upper bound).
    expected_max: f64,
}

impl AnomalyEvent {
    /// Creates a new anomaly event.
    pub fn new(
        indicator: AnomalyIndicator,
        detected_at_level: VerificationLevel,
        evidence_description: String,
        metric_value: f64,
        expected_min: f64,
        expected_max: f64,
    ) -> Self {
        Self {
            indicator,
            detected_at_level,
            evidence_description,
            metric_value,
            expected_min,
            expected_max,
        }
    }

    pub fn indicator(&self) -> AnomalyIndicator { self.indicator }
    pub fn detected_at_level(&self) -> VerificationLevel { self.detected_at_level }
    pub fn evidence_description(&self) -> &str { &self.evidence_description }
    pub fn metric_value(&self) -> f64 { self.metric_value }
    pub fn expected_min(&self) -> f64 { self.expected_min }
    pub fn expected_max(&self) -> f64 { self.expected_max }

    /// Returns whether the metric is outside the expected range.
    pub fn is_out_of_range(&self) -> bool {
        self.metric_value < self.expected_min || self.metric_value > self.expected_max
    }
}

impl core::fmt::Display for AnomalyEvent {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Anomaly({}, level={}, metric={:.4}, range=[{:.4}, {:.4}])",
            self.indicator.label(),
            self.detected_at_level.label(),
            self.metric_value,
            self.expected_min,
            self.expected_max
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicator_roundtrip() {
        for code in 0x01..=0x05u8 {
            let ind = AnomalyIndicator::from_u8(code).unwrap();
            assert_eq!(ind.as_u8(), code);
        }
    }

    #[test]
    fn indicator_rejects_invalid() {
        assert!(AnomalyIndicator::from_u8(0x00).is_err());
        assert!(AnomalyIndicator::from_u8(0x06).is_err());
        assert!(AnomalyIndicator::from_u8(0xFF).is_err());
    }

    #[test]
    fn indicator_labels() {
        assert_eq!(AnomalyIndicator::EntropyDeviation.label(), "EntropyDeviation");
        assert_eq!(AnomalyIndicator::TemporalAnchorFailure.label(), "TemporalAnchorFailure");
    }

    #[test]
    fn recommended_escalation_at_least_l2() {
        for code in 0x01..=0x05u8 {
            let ind = AnomalyIndicator::from_u8(code).unwrap();
            assert!(
                ind.recommended_escalation() >= VerificationLevel::CheckpointVerified,
                "{:?} should escalate to at least L2", ind
            );
        }
    }

    #[test]
    fn severity_in_range() {
        for code in 0x01..=0x05u8 {
            let ind = AnomalyIndicator::from_u8(code).unwrap();
            let s = ind.severity();
            assert!((0.0..=1.0).contains(&s), "{:?} severity {s} out of [0,1]", ind);
        }
    }

    #[test]
    fn temporal_anchor_failure_most_severe() {
        let severities: Vec<(AnomalyIndicator, f64)> = (0x01..=0x05u8)
            .map(|c| {
                let ind = AnomalyIndicator::from_u8(c).unwrap();
                (ind, ind.severity())
            })
            .collect();
        let max = severities.iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).unwrap();
        assert_eq!(max.0, AnomalyIndicator::TemporalAnchorFailure);
    }

    #[test]
    fn anomaly_event_creation() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::EntropyDeviation,
            VerificationLevel::CheckpointVerified,
            "entropy too low".to_string(),
            0.5,
            1.0,
            10.0,
        );
        assert_eq!(event.indicator(), AnomalyIndicator::EntropyDeviation);
        assert!(event.is_out_of_range());
    }

    #[test]
    fn anomaly_event_in_range() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::TimingAnomaly,
            VerificationLevel::SelfReported,
            "timing ok".to_string(),
            5.0,
            1.0,
            10.0,
        );
        assert!(!event.is_out_of_range());
    }

    #[test]
    fn anomaly_event_display() {
        let event = AnomalyEvent::new(
            AnomalyIndicator::CheckpointInconsistency,
            VerificationLevel::DVPVerified,
            "hash mismatch".to_string(),
            0.0,
            0.0,
            0.0,
        );
        let s = format!("{event}");
        assert!(s.contains("CheckpointInconsistency"));
        assert!(s.contains("DVPVerified"));
    }
}
