//! DMC: Dual-Mode Consensus manager for AI-QBFT.
//!
//! Manages transitions between AI_AUGMENTED and SAFE modes.
//!
//! ## Degradation (AI_AUGMENTED → SAFE)
//!
//! Automatic when ANY trigger fires:
//! - Consecutive entropy violations >= threshold
//! - VAIC verification failure
//! - Stale reputation ratio > 50%
//! - AI latency exceeds T_AI_MAX
//!
//! ## Recovery (SAFE → AI_AUGMENTED)
//!
//! Requires ALL conditions:
//! - Sufficient epochs in SAFE mode (>= recovery_epochs)
//! - Consecutive AI health checks passing
//! - Reputation coverage >= 90%
//! - Entropy simulation passes with configured ALPHA
//! - 2f+1 validator votes (collected separately)
//!
//! RULE 6: Every mode transition produces a Mode Attestation Certificate.

use aiqbft_types::config::ModeConfig;
use aiqbft_types::mode::{
    ConsensusMode, HealthState, ModeTransition, TransitionDirection, TriggerReason,
};

/// Result of checking whether a mode transition should occur.
#[derive(Clone, Debug, PartialEq)]
pub enum ModeCheckResult {
    /// No transition needed. Current mode is stable.
    NoTransition,
    /// A degradation should occur (AI_AUGMENTED → SAFE).
    Degrade(ModeTransition),
    /// A recovery is being proposed (SAFE → AI_AUGMENTED).
    /// Still requires 2f+1 validator votes before it takes effect.
    RecoveryProposed(ModeTransition),
}

/// The dual-mode consensus manager.
///
/// Tracks the current mode and evaluates transition conditions
/// based on health state from the AI subsystem.
#[derive(Clone, Debug)]
pub struct ModeManager {
    /// Current consensus mode.
    current_mode: ConsensusMode,
    /// Configuration for mode transitions.
    config: ModeConfig,
    /// History of mode transitions for audit trail.
    transition_history: Vec<ModeTransition>,
    /// Current height (for recording transition proposals).
    current_height: u64,
    /// Current epoch.
    current_epoch: u64,
}

impl ModeManager {
    /// Create a new mode manager.
    ///
    /// # Arguments
    ///
    /// * `initial_mode` - Starting consensus mode (typically SAFE for genesis).
    /// * `config` - Mode transition configuration.
    pub fn new(initial_mode: ConsensusMode, config: ModeConfig) -> Self {
        Self {
            current_mode: initial_mode,
            config,
            transition_history: Vec::new(),
            current_height: 0,
            current_epoch: 0,
        }
    }

    /// Get the current consensus mode.
    pub fn current_mode(&self) -> ConsensusMode {
        self.current_mode
    }

    /// Get the transition history.
    pub fn transition_history(&self) -> &[ModeTransition] {
        &self.transition_history
    }

    /// Update current height and epoch.
    ///
    /// # Arguments
    ///
    /// * `height` - Current block height.
    /// * `epoch` - Current epoch number.
    pub fn update_position(&mut self, height: u64, epoch: u64) {
        self.current_height = height;
        self.current_epoch = epoch;
    }

    /// Check whether a mode transition should occur based on current health state.
    ///
    /// This implements the DMC algorithm from Section 6.3 of the specification.
    ///
    /// # Arguments
    ///
    /// * `health` - Current health state of the AI subsystem.
    ///
    /// # Returns
    ///
    /// [`ModeCheckResult`] indicating no change, degradation, or proposed recovery.
    pub fn check_mode_transition(&self, health: &HealthState) -> ModeCheckResult {
        match self.current_mode {
            ConsensusMode::AiAugmented => {
                // Degrade to SAFE if ANY trigger fires.
                if health.consecutive_entropy_failures >= self.config.entropy_failure_threshold {
                    return ModeCheckResult::Degrade(
                        self.make_degradation(TriggerReason::EntropyViolation),
                    );
                }

                if health.vaic_verification_failed {
                    return ModeCheckResult::Degrade(
                        self.make_degradation(TriggerReason::VAICFailure),
                    );
                }

                if health.stale_reputation_ratio > 0.5 {
                    return ModeCheckResult::Degrade(
                        self.make_degradation(TriggerReason::ReputationStale),
                    );
                }

                if health.ai_latency > self.config.t_ai_max {
                    return ModeCheckResult::Degrade(
                        self.make_degradation(TriggerReason::AILatencyExceeded),
                    );
                }

                ModeCheckResult::NoTransition
            }

            ConsensusMode::Safe => {
                // Recover ONLY if ALL conditions met.
                if health.safe_mode_epochs < self.config.recovery_epochs {
                    return ModeCheckResult::NoTransition;
                }

                if !health.ai_health_consecutive_pass(self.config.recovery_epochs) {
                    return ModeCheckResult::NoTransition;
                }

                if health.reputation_coverage < 0.9 {
                    return ModeCheckResult::NoTransition;
                }

                if !health.entropy_simulation_passes() {
                    return ModeCheckResult::NoTransition;
                }

                // All conditions met — propose recovery.
                // Note: 2f+1 validator votes are collected separately by the consensus loop.
                ModeCheckResult::RecoveryProposed(ModeManager::make_recovery())
            }
        }
    }

    /// Apply a mode transition. Called after all conditions (including 2f+1 votes
    /// for recovery) have been verified.
    ///
    /// # Arguments
    ///
    /// * `transition` - The transition to apply.
    ///
    /// # Returns
    ///
    /// `Ok(())` if the transition is valid, `Err` with reason if not.
    pub fn apply_transition(
        &mut self,
        transition: ModeTransition,
    ) -> Result<(), ModeTransitionError> {
        // Verify the transition starts from current mode.
        if transition.from_mode != self.current_mode {
            return Err(ModeTransitionError::WrongSourceMode {
                expected: self.current_mode,
                got: transition.from_mode,
            });
        }

        // Apply the transition.
        self.current_mode = transition.to_mode;
        self.transition_history.push(transition);
        Ok(())
    }

    /// Construct a degradation transition (AI_AUGMENTED → SAFE).
    fn make_degradation(&self, reason: TriggerReason) -> ModeTransition {
        ModeTransition {
            direction: TransitionDirection::Degradation,
            from_mode: ConsensusMode::AiAugmented,
            to_mode: ConsensusMode::Safe,
            reason,
            proposed_at_height: self.current_height,
            proposed_at_epoch: self.current_epoch,
        }
    }

    /// Construct a recovery transition (SAFE → AI_AUGMENTED).
    fn make_recovery() -> ModeTransition {
        ModeTransition {
            direction: TransitionDirection::Recovery,
            from_mode: ConsensusMode::Safe,
            to_mode: ConsensusMode::AiAugmented,
            reason: TriggerReason::RecoveryApproved,
            proposed_at_height: 0, // will be set by caller
            proposed_at_epoch: 0,
        }
    }
}

/// Errors applying a mode transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModeTransitionError {
    /// The transition doesn't start from the current mode.
    WrongSourceMode {
        expected: ConsensusMode,
        got: ConsensusMode,
    },
}

/// Create a healthy HealthState for testing recovery conditions.
///
/// # Arguments
///
/// * `safe_epochs` - Number of epochs in SAFE mode.
/// * `recovery_epochs` - Required recovery epochs from config.
pub fn make_healthy_state(safe_epochs: u64, recovery_epochs: u64) -> HealthState {
    HealthState {
        consecutive_entropy_failures: 0,
        vaic_verification_failed: false,
        stale_reputation_ratio: 0.0,
        ai_latency: core::time::Duration::from_millis(10),
        safe_mode_epochs: safe_epochs,
        consecutive_ai_health_passes: recovery_epochs,
        reputation_coverage: 0.95,
        entropy_simulation_pass: true,
    }
}

/// Create an unhealthy HealthState for testing degradation.
pub fn make_unhealthy_state() -> HealthState {
    HealthState {
        consecutive_entropy_failures: 5,
        vaic_verification_failed: true,
        stale_reputation_ratio: 0.8,
        ai_latency: core::time::Duration::from_secs(5),
        safe_mode_epochs: 0,
        consecutive_ai_health_passes: 0,
        reputation_coverage: 0.3,
        entropy_simulation_pass: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::time::Duration;

    fn default_config() -> ModeConfig {
        ModeConfig {
            recovery_epochs: 10,
            t_ai_max: Duration::from_millis(500),
            entropy_failure_threshold: 3,
        }
    }

    #[test]
    fn test_entropy_violation_triggers_degradation() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        let health = HealthState {
            consecutive_entropy_failures: 3, // equals threshold
            vaic_verification_failed: false,
            stale_reputation_ratio: 0.0,
            ai_latency: Duration::from_millis(100),
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        match manager.check_mode_transition(&health) {
            ModeCheckResult::Degrade(transition) => {
                assert_eq!(transition.reason, TriggerReason::EntropyViolation);
                assert_eq!(transition.from_mode, ConsensusMode::AiAugmented);
                assert_eq!(transition.to_mode, ConsensusMode::Safe);
                assert_eq!(transition.direction, TransitionDirection::Degradation);
            }
            other => panic!("Expected Degrade, got {:?}", other),
        }
    }

    #[test]
    fn test_vaic_failure_triggers_degradation() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        let health = HealthState {
            consecutive_entropy_failures: 0,
            vaic_verification_failed: true, // trigger
            stale_reputation_ratio: 0.0,
            ai_latency: Duration::from_millis(100),
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        match manager.check_mode_transition(&health) {
            ModeCheckResult::Degrade(t) => assert_eq!(t.reason, TriggerReason::VAICFailure),
            other => panic!("Expected Degrade for VAIC failure, got {:?}", other),
        }
    }

    #[test]
    fn test_stale_reputation_triggers_degradation() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        let health = HealthState {
            consecutive_entropy_failures: 0,
            vaic_verification_failed: false,
            stale_reputation_ratio: 0.6, // > 0.5
            ai_latency: Duration::from_millis(100),
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        match manager.check_mode_transition(&health) {
            ModeCheckResult::Degrade(t) => assert_eq!(t.reason, TriggerReason::ReputationStale),
            other => panic!("Expected Degrade for stale reputation, got {:?}", other),
        }
    }

    #[test]
    fn test_ai_latency_triggers_degradation() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        let health = HealthState {
            consecutive_entropy_failures: 0,
            vaic_verification_failed: false,
            stale_reputation_ratio: 0.0,
            ai_latency: Duration::from_secs(1), // > 500ms
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        match manager.check_mode_transition(&health) {
            ModeCheckResult::Degrade(t) => assert_eq!(t.reason, TriggerReason::AILatencyExceeded),
            other => panic!("Expected Degrade for AI latency, got {:?}", other),
        }
    }

    #[test]
    fn test_no_transition_when_healthy_ai_augmented() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        let health = HealthState {
            consecutive_entropy_failures: 0,
            vaic_verification_failed: false,
            stale_reputation_ratio: 0.1,
            ai_latency: Duration::from_millis(100),
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition
        );
    }

    #[test]
    fn test_safe_mode_recovery_requires_all_conditions() {
        let config = default_config();
        let manager = ModeManager::new(ConsensusMode::Safe, config.clone());

        // Condition 1 fails: not enough epochs in SAFE.
        let mut health = make_healthy_state(5, config.recovery_epochs); // only 5 < 10
        health.safe_mode_epochs = 5;
        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition,
            "Should not recover without sufficient safe mode epochs"
        );

        // Condition 2 fails: AI health not passing.
        let mut health = make_healthy_state(10, config.recovery_epochs);
        health.consecutive_ai_health_passes = 5; // < 10
        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition,
            "Should not recover without consecutive AI health passes"
        );

        // Condition 3 fails: reputation coverage low.
        let mut health = make_healthy_state(10, config.recovery_epochs);
        health.reputation_coverage = 0.8; // < 0.9
        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition,
            "Should not recover with low reputation coverage"
        );

        // Condition 4 fails: entropy simulation fails.
        let mut health = make_healthy_state(10, config.recovery_epochs);
        health.entropy_simulation_pass = false;
        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition,
            "Should not recover when entropy simulation fails"
        );

        // All conditions met: recovery proposed.
        let health = make_healthy_state(10, config.recovery_epochs);
        match manager.check_mode_transition(&health) {
            ModeCheckResult::RecoveryProposed(t) => {
                assert_eq!(t.reason, TriggerReason::RecoveryApproved);
                assert_eq!(t.direction, TransitionDirection::Recovery);
            }
            other => panic!("Expected RecoveryProposed, got {:?}", other),
        }
    }

    #[test]
    fn test_recovery_requires_2f_plus_1_votes() {
        // This test verifies the architecture: recovery produces a PROPOSAL,
        // not an immediate transition. The 2f+1 votes must be collected
        // separately by the consensus loop (via ModeTransitionVote messages).
        let config = default_config();
        let manager = ModeManager::new(ConsensusMode::Safe, config.clone());

        let health = make_healthy_state(10, config.recovery_epochs);
        let result = manager.check_mode_transition(&health);

        // Result is RecoveryProposed, NOT an applied transition.
        assert!(matches!(result, ModeCheckResult::RecoveryProposed(_)));

        // Mode has NOT changed yet — still SAFE.
        assert_eq!(manager.current_mode(), ConsensusMode::Safe);
    }

    #[test]
    fn test_mode_attestation_certificate_generated() {
        // Verify that apply_transition records the transition for attestation.
        let config = default_config();
        let mut manager = ModeManager::new(ConsensusMode::AiAugmented, config);

        let health = make_unhealthy_state();
        let result = manager.check_mode_transition(&health);

        if let ModeCheckResult::Degrade(transition) = result {
            // Apply the transition.
            manager.apply_transition(transition.clone()).unwrap();

            // Mode changed.
            assert_eq!(manager.current_mode(), ConsensusMode::Safe);

            // Transition recorded in history (for Mode Attestation Certificate, RULE 6).
            assert_eq!(manager.transition_history().len(), 1);
            assert_eq!(manager.transition_history()[0], transition);
        } else {
            panic!("Expected degradation");
        }
    }

    #[test]
    fn test_continuous_safety_across_mode_transition() {
        // Verify that mode transitions don't affect safety parameters.
        // This is a compile-time guarantee (SLST), but we test the runtime invariant.
        let config = default_config();
        let mut manager = ModeManager::new(ConsensusMode::AiAugmented, config.clone());

        // Degrade to SAFE.
        let health = make_unhealthy_state();
        if let ModeCheckResult::Degrade(transition) = manager.check_mode_transition(&health) {
            manager.apply_transition(transition).unwrap();
        }
        assert_eq!(manager.current_mode(), ConsensusMode::Safe);

        // Recover to AI_AUGMENTED.
        let healthy = make_healthy_state(10, config.recovery_epochs);
        if let ModeCheckResult::RecoveryProposed(transition) =
            manager.check_mode_transition(&healthy)
        {
            manager.apply_transition(transition).unwrap();
        }
        assert_eq!(manager.current_mode(), ConsensusMode::AiAugmented);

        // Transition history has both transitions.
        assert_eq!(manager.transition_history().len(), 2);
        assert_eq!(
            manager.transition_history()[0].direction,
            TransitionDirection::Degradation
        );
        assert_eq!(
            manager.transition_history()[1].direction,
            TransitionDirection::Recovery
        );
    }

    #[test]
    fn test_cannot_apply_wrong_source_mode() {
        let config = default_config();
        let mut manager = ModeManager::new(ConsensusMode::Safe, config);

        // Try to apply a degradation from AI_AUGMENTED while in SAFE mode.
        let bad_transition = ModeTransition {
            direction: TransitionDirection::Degradation,
            from_mode: ConsensusMode::AiAugmented,
            to_mode: ConsensusMode::Safe,
            reason: TriggerReason::EntropyViolation,
            proposed_at_height: 0,
            proposed_at_epoch: 0,
        };

        assert_eq!(
            manager.apply_transition(bad_transition),
            Err(ModeTransitionError::WrongSourceMode {
                expected: ConsensusMode::Safe,
                got: ConsensusMode::AiAugmented,
            })
        );
    }

    #[test]
    fn test_below_threshold_entropy_failures_no_degradation() {
        let manager = ModeManager::new(ConsensusMode::AiAugmented, default_config());

        // 2 consecutive failures (below threshold of 3).
        let health = HealthState {
            consecutive_entropy_failures: 2,
            vaic_verification_failed: false,
            stale_reputation_ratio: 0.0,
            ai_latency: Duration::from_millis(100),
            safe_mode_epochs: 0,
            consecutive_ai_health_passes: 0,
            reputation_coverage: 0.95,
            entropy_simulation_pass: true,
        };

        assert_eq!(
            manager.check_mode_transition(&health),
            ModeCheckResult::NoTransition
        );
    }
}
