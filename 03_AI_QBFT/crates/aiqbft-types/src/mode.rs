//! Consensus mode types for AI-QBFT Dual-Mode Consensus (DMC).
//!
//! The protocol operates in one of two modes:
//! - [`ConsensusMode::AiAugmented`]: AI reputation influences leader selection (ALPHA > 0).
//! - [`ConsensusMode::Safe`]: Pure VRF leader selection (ALPHA = 0).
//!
//! Mode transitions produce cryptographic attestation certificates for on-chain audit.

use crate::crypto::{DilithiumSignature, Hash256};
use crate::validator::ValidatorId;

/// The two operating modes of the AI-QBFT protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConsensusMode {
    /// AI-augmented mode: reputation scores influence leader selection.
    /// ALPHA > 0. VAIC contains actual entropy computation.
    AiAugmented,
    /// Safe mode: pure VRF leader selection. ALPHA = 0.
    /// VAIC still present (with alpha_effective=0, max entropy).
    Safe,
}

/// Reason why a mode transition was triggered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TriggerReason {
    /// Shannon entropy fell below H_min for consecutive rounds.
    EntropyViolation,
    /// VAIC verification failed (certificate was invalid).
    VAICFailure,
    /// Too many validators have stale/missing reputation scores.
    ReputationStale,
    /// AI service latency exceeded T_AI_MAX.
    AILatencyExceeded,
    /// AI service is completely unreachable.
    AIServiceDown,
    /// Recovery conditions met: sustained health + 2f+1 validator votes.
    RecoveryApproved,
    /// Genesis ceremony stage transition (G0 -> G1 -> G2 -> G3).
    GenesisCeremony { stage: u8 },
}

/// Direction of a mode transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransitionDirection {
    /// Degrading from AI_AUGMENTED to SAFE.
    Degradation,
    /// Recovering from SAFE to AI_AUGMENTED.
    Recovery,
}

/// A proposed mode transition, before it has been attested.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeTransition {
    /// Which direction the transition goes.
    pub direction: TransitionDirection,
    /// The mode we are transitioning FROM.
    pub from_mode: ConsensusMode,
    /// The mode we are transitioning TO.
    pub to_mode: ConsensusMode,
    /// Why the transition was triggered.
    pub reason: TriggerReason,
    /// Height at which transition was proposed.
    pub proposed_at_height: u64,
    /// Epoch at which transition was proposed.
    pub proposed_at_epoch: u64,
}

/// Cryptographic attestation certificate for a mode transition.
/// Included in the first block after a mode change (RULE 6).
///
/// Contains evidence of the trigger, the transition details, and
/// 2f+1 Dilithium-3 signatures from validators who agreed.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeAttestation {
    /// The transition being attested.
    pub transition: ModeTransition,
    /// Evidence supporting the trigger reason.
    /// For degradation: health check data, entropy measurements, latency records.
    /// For recovery: sustained health proof, vote collection.
    pub evidence: Vec<u8>,
    /// Hash of the evidence for compact verification.
    pub evidence_hash: Hash256,
    /// Validator signatures attesting to this transition (must be >= 2f+1).
    pub attestation_signatures: Vec<AttestationVote>,
}

/// A single validator's vote attesting to a mode transition.
#[derive(Clone, Debug, PartialEq)]
pub struct AttestationVote {
    /// The validator casting this attestation vote.
    pub validator_id: ValidatorId,
    /// Dilithium-3 signature over the transition details + evidence hash.
    pub signature: DilithiumSignature,
}

/// Health state of the AI subsystem, used by DMC mode manager.
#[derive(Clone, Debug, PartialEq)]
pub struct HealthState {
    /// Number of consecutive rounds where entropy fell below H_min.
    pub consecutive_entropy_failures: u32,
    /// Whether the last VAIC verification failed.
    pub vaic_verification_failed: bool,
    /// Fraction of validators with stale reputation data (0.0 to 1.0).
    pub stale_reputation_ratio: f64,
    /// Latest measured AI service response latency.
    pub ai_latency: core::time::Duration,
    /// Number of consecutive epochs in SAFE mode.
    pub safe_mode_epochs: u64,
    /// Number of consecutive epochs where AI health check passed.
    pub consecutive_ai_health_passes: u64,
    /// Fraction of validators covered by fresh reputation data.
    pub reputation_coverage: f64,
    /// Whether a simulated entropy check with configured ALPHA passes.
    pub entropy_simulation_pass: bool,
}

impl HealthState {
    /// Check if AI health has been passing for the required number of consecutive epochs.
    ///
    /// # Arguments
    ///
    /// * `required_epochs` - Number of consecutive passing epochs required.
    pub fn ai_health_consecutive_pass(&self, required_epochs: u64) -> bool {
        self.consecutive_ai_health_passes >= required_epochs
    }

    /// Check if entropy simulation passes with the given alpha.
    pub fn entropy_simulation_passes(&self) -> bool {
        self.entropy_simulation_pass
    }
}
