//! AI service port implementations for AI-QBFT.
//!
//! Provides a mock AI reputation service for testing the SLST
//! (Safety-Liveness Separation Theorem) boundary. The real AI service
//! will communicate via gRPC in Phase 3.

use aiqbft_core::ports::AIServicePort;
use aiqbft_types::mode::HealthState;
use aiqbft_types::reputation::{ReputationScore, ReputationSnapshot};
use aiqbft_types::validator::ValidatorId;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Mock AI service returning configurable reputation scores and timeouts.
///
/// Enforces the SLST boundary: AI can only influence liveness parameters
/// (reputation scores, timeout suggestions), never safety parameters.
pub struct MockAIService {
    /// Pre-configured reputation scores per epoch
    scores: Arc<Mutex<Vec<ReputationSnapshot>>>,
    /// Default reputation score for unknown epochs
    default_score: f64,
    /// Timeout suggestion in milliseconds
    timeout_ms: u64,
    /// Whether the service is healthy
    healthy: bool,
}

impl MockAIService {
    /// Create a mock AI service with default settings.
    pub fn new() -> Self {
        Self {
            scores: Arc::new(Mutex::new(Vec::new())),
            default_score: 1.0,
            timeout_ms: 3000,
            healthy: true,
        }
    }

    /// Create an unhealthy mock service (simulates AI service failure).
    pub fn unhealthy() -> Self {
        Self {
            scores: Arc::new(Mutex::new(Vec::new())),
            default_score: 1.0,
            timeout_ms: 3000,
            healthy: false,
        }
    }

    /// Set the default reputation score for all validators.
    pub fn with_default_score(mut self, score: f64) -> Self {
        self.default_score = score;
        self
    }

    /// Set the timeout suggestion.
    pub fn with_timeout_ms(mut self, ms: u64) -> Self {
        self.timeout_ms = ms;
        self
    }

    /// Add a specific reputation snapshot for an epoch.
    pub fn add_snapshot(&self, snapshot: ReputationSnapshot) {
        self.scores.lock().unwrap().push(snapshot);
    }

    /// Create a default reputation snapshot for a set of validators.
    pub fn default_snapshot(&self, epoch: u64, validators: &[ValidatorId]) -> ReputationSnapshot {
        let scores: Vec<ReputationScore> = validators
            .iter()
            .map(|v| ReputationScore {
                validator_id: v.clone(),
                score: self.default_score,
                epoch,
            })
            .collect();

        ReputationSnapshot {
            epoch,
            scores,
            merkle_root: [0u8; 32],
        }
    }
}

impl Default for MockAIService {
    fn default() -> Self {
        Self::new()
    }
}

impl AIServicePort for MockAIService {
    fn get_reputation_scores(&self, epoch: u64) -> Result<ReputationSnapshot, String> {
        if !self.healthy {
            return Err("AI service unavailable (DMC fallback should activate)".to_string());
        }

        let snapshots = self.scores.lock().unwrap();
        if let Some(snapshot) = snapshots.iter().find(|s| s.epoch == epoch) {
            Ok(snapshot.clone())
        } else {
            // Return a default snapshot with uniform scores
            Ok(ReputationSnapshot {
                epoch,
                scores: vec![],
                merkle_root: [0u8; 32],
            })
        }
    }

    fn suggest_timeout(&self, _round: u64, _view: u64) -> Result<Duration, String> {
        if !self.healthy {
            return Err("AI service unavailable".to_string());
        }
        Ok(Duration::from_millis(self.timeout_ms))
    }

    fn health_check(&self) -> Result<HealthState, String> {
        Ok(HealthState {
            consecutive_entropy_failures: 0,
            vaic_verification_failed: false,
            stale_reputation_ratio: if self.healthy { 0.0 } else { 1.0 },
            ai_latency: Duration::from_millis(if self.healthy { 50 } else { 10_000 }),
            safe_mode_epochs: if self.healthy { 0 } else { 5 },
            consecutive_ai_health_passes: if self.healthy { 10 } else { 0 },
            reputation_coverage: if self.healthy { 1.0 } else { 0.0 },
            entropy_simulation_pass: self.healthy,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vid(id: u8) -> ValidatorId {
        ValidatorId(vec![id; 32])
    }

    #[test]
    fn test_mock_ai_service_reputation() {
        let service = MockAIService::new().with_default_score(0.8);
        let validators = vec![make_vid(1), make_vid(2), make_vid(3)];
        let snapshot = service.default_snapshot(1, &validators);
        service.add_snapshot(snapshot.clone());

        let result = service.get_reputation_scores(1).unwrap();
        assert_eq!(result.scores.len(), 3);
        assert!((result.scores[0].score - 0.8).abs() < f64::EPSILON);
    }

    #[test]
    fn test_mock_ai_service_unknown_epoch() {
        let service = MockAIService::new();
        let result = service.get_reputation_scores(999).unwrap();
        assert!(result.scores.is_empty()); // No validators configured
    }

    #[test]
    fn test_mock_ai_service_timeout() {
        let service = MockAIService::new().with_timeout_ms(5000);
        let timeout = service.suggest_timeout(1, 0).unwrap();
        assert_eq!(timeout, Duration::from_millis(5000));
    }

    #[test]
    fn test_mock_ai_service_unhealthy() {
        let service = MockAIService::unhealthy();
        assert!(service.get_reputation_scores(1).is_err());
        assert!(service.suggest_timeout(1, 0).is_err());
    }

    #[test]
    fn test_mock_ai_service_health_check_healthy() {
        let service = MockAIService::new();
        let health = service.health_check().unwrap();
        assert_eq!(health.consecutive_entropy_failures, 0);
        assert!(!health.vaic_verification_failed);
        assert!(health.stale_reputation_ratio < 0.01);
    }

    #[test]
    fn test_mock_ai_service_health_check_unhealthy() {
        let service = MockAIService::unhealthy();
        let health = service.health_check().unwrap();
        assert!(health.stale_reputation_ratio > 0.9);
        assert!(health.safe_mode_epochs > 0);
    }
}
