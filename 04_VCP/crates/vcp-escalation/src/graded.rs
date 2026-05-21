//! Graded verification results for AVE.
//!
//! Unlike v0.1 which returned binary pass/fail, AVE produces graded
//! results that allow downstream systems to make risk-proportional
//! decisions.

use vcp_types::verification_level::VerificationLevel;

/// A graded verification result.
///
/// Captures partial verification outcomes with confidence intervals,
/// allowing risk-proportional downstream decisions.
#[derive(Debug, Clone)]
pub struct GradedVerificationResult {
    /// Number of checkpoints that verified successfully.
    verified_count: u32,
    /// Number of checkpoints that failed verification.
    failed_count: u32,
    /// Number of checkpoints that timed out.
    timed_out_count: u32,
    /// The achieved verification level.
    achieved_level: VerificationLevel,
    /// Confidence in the result (0.0 to 1.0).
    confidence: f64,
    /// Whether escalation is recommended.
    escalation_recommended: bool,
    /// Optional reason for escalation recommendation.
    escalation_reason: Option<String>,
}

impl GradedVerificationResult {
    /// Creates a new graded verification result.
    pub fn new(
        verified_count: u32,
        failed_count: u32,
        timed_out_count: u32,
        achieved_level: VerificationLevel,
        confidence: f64,
        escalation_recommended: bool,
        escalation_reason: Option<String>,
    ) -> Self {
        Self {
            verified_count,
            failed_count,
            timed_out_count,
            achieved_level,
            confidence: confidence.clamp(0.0, 1.0),
            escalation_recommended,
            escalation_reason,
        }
    }

    pub fn verified_count(&self) -> u32 { self.verified_count }
    pub fn failed_count(&self) -> u32 { self.failed_count }
    pub fn timed_out_count(&self) -> u32 { self.timed_out_count }
    pub fn achieved_level(&self) -> VerificationLevel { self.achieved_level }
    pub fn confidence(&self) -> f64 { self.confidence }
    pub fn escalation_recommended(&self) -> bool { self.escalation_recommended }
    pub fn escalation_reason(&self) -> Option<&str> { self.escalation_reason.as_deref() }

    /// Returns the total number of checkpoints processed.
    pub fn total_count(&self) -> u32 {
        self.verified_count + self.failed_count + self.timed_out_count
    }

    /// Returns the verification rate (verified / total).
    pub fn verification_rate(&self) -> f64 {
        let total = self.total_count();
        if total == 0 {
            return 0.0;
        }
        self.verified_count as f64 / total as f64
    }

    /// Returns the failure rate (failed / total).
    pub fn failure_rate(&self) -> f64 {
        let total = self.total_count();
        if total == 0 {
            return 0.0;
        }
        self.failed_count as f64 / total as f64
    }

    /// Returns whether the result represents a clean pass (no failures, no timeouts).
    pub fn is_clean_pass(&self) -> bool {
        self.failed_count == 0 && self.timed_out_count == 0 && self.verified_count > 0
    }

    /// Returns whether the result has any failures.
    pub fn has_failures(&self) -> bool {
        self.failed_count > 0
    }

    /// Computes the effective trust considering verification rate and confidence.
    ///
    /// `effective_trust = base_trust(level) * verification_rate * confidence`
    pub fn effective_trust(&self) -> f64 {
        self.achieved_level.base_trust() * self.verification_rate() * self.confidence
    }
}

impl core::fmt::Display for GradedVerificationResult {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "GradedResult(verified={}, failed={}, timeout={}, level={}, confidence={:.2}{})",
            self.verified_count,
            self.failed_count,
            self.timed_out_count,
            self.achieved_level.label(),
            self.confidence,
            if self.escalation_recommended { ", ESCALATE" } else { "" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_pass() {
        let result = GradedVerificationResult::new(
            100, 0, 0,
            VerificationLevel::CheckpointVerified,
            0.95,
            false, None,
        );
        assert!(result.is_clean_pass());
        assert!(!result.has_failures());
        assert_eq!(result.total_count(), 100);
        assert!((result.verification_rate() - 1.0).abs() < 1e-10);
        assert_eq!(result.failure_rate(), 0.0);
    }

    #[test]
    fn partial_pass() {
        let result = GradedVerificationResult::new(
            80, 15, 5,
            VerificationLevel::CheckpointVerified,
            0.80,
            true,
            Some("15 failures detected".to_string()),
        );
        assert!(!result.is_clean_pass());
        assert!(result.has_failures());
        assert_eq!(result.total_count(), 100);
        assert!((result.verification_rate() - 0.8).abs() < 1e-10);
        assert!((result.failure_rate() - 0.15).abs() < 1e-10);
        assert!(result.escalation_recommended());
        assert_eq!(result.escalation_reason(), Some("15 failures detected"));
    }

    #[test]
    fn effective_trust_computation() {
        let result = GradedVerificationResult::new(
            80, 20, 0,
            VerificationLevel::CheckpointVerified, // base_trust = 0.6
            0.90,
            false, None,
        );
        // effective = 0.6 * 0.8 * 0.9 = 0.432
        assert!((result.effective_trust() - 0.432).abs() < 1e-10);
    }

    #[test]
    fn zero_total_count() {
        let result = GradedVerificationResult::new(
            0, 0, 0,
            VerificationLevel::SelfReported,
            0.0,
            false, None,
        );
        assert_eq!(result.total_count(), 0);
        assert_eq!(result.verification_rate(), 0.0);
        assert_eq!(result.failure_rate(), 0.0);
        assert!(!result.is_clean_pass());
    }

    #[test]
    fn confidence_clamped() {
        let result = GradedVerificationResult::new(
            10, 0, 0,
            VerificationLevel::TEEAttested,
            1.5, // Should be clamped to 1.0
            false, None,
        );
        assert_eq!(result.confidence(), 1.0);
    }

    #[test]
    fn confidence_clamped_negative() {
        let result = GradedVerificationResult::new(
            10, 0, 0,
            VerificationLevel::TEEAttested,
            -0.5, // Should be clamped to 0.0
            false, None,
        );
        assert_eq!(result.confidence(), 0.0);
    }

    #[test]
    fn all_failures() {
        let result = GradedVerificationResult::new(
            0, 50, 0,
            VerificationLevel::SelfReported,
            0.99,
            true,
            Some("all failed".to_string()),
        );
        assert!(result.has_failures());
        assert!(!result.is_clean_pass());
        assert_eq!(result.verification_rate(), 0.0);
        assert!((result.failure_rate() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn display_format() {
        let result = GradedVerificationResult::new(
            90, 5, 5,
            VerificationLevel::DVPVerified,
            0.85,
            true,
            Some("failures".to_string()),
        );
        let s = format!("{result}");
        assert!(s.contains("verified=90"));
        assert!(s.contains("failed=5"));
        assert!(s.contains("ESCALATE"));
    }

    #[test]
    fn display_no_escalation() {
        let result = GradedVerificationResult::new(
            100, 0, 0,
            VerificationLevel::FormallyProven,
            1.0,
            false, None,
        );
        let s = format!("{result}");
        assert!(!s.contains("ESCALATE"));
    }
}
