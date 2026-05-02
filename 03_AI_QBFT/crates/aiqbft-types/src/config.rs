//! Configuration types for AI-QBFT with SLST parameter separation.
//!
//! Parameters are strictly classified as:
//! - **Safety (S)**: Quorum thresholds, commit rules, signature verification.
//!   These are compile-time or genesis-time constants. AI CANNOT modify them.
//! - **Liveness (L)**: Leader identity, timeout, ALPHA, reputation.
//!   AI can influence these through the typed gRPC interface.
//!
//! This separation is the core of the SLST mechanism.

use core::time::Duration;

/// Complete consensus configuration with SLST parameter separation.
#[derive(Clone, Debug, PartialEq)]
pub struct ConsensusConfig {
    /// Safety parameters — immutable after genesis.
    pub safety: SafetyParams,
    /// Liveness parameters — AI can influence via gRPC.
    pub liveness: LivenessParams,
    /// Mode transition parameters.
    pub mode: ModeConfig,
}

/// Safety parameters (S-set) under SLST classification.
/// AI process CANNOT modify these. They are set at genesis and compiled
/// into the binary or loaded from genesis block.
///
/// These parameters control:
/// - How many faults are tolerated
/// - What constitutes a valid quorum
/// - What cryptographic scheme is used
#[derive(Clone, Debug, PartialEq)]
pub struct SafetyParams {
    /// Number of validators. Set at genesis. Changes only via governance.
    pub validator_count: usize,
    /// Maximum Byzantine faults: f = floor((n-1)/3).
    /// Derived from `validator_count`, not independently configurable.
    pub max_byzantine: usize,
    /// Quorum threshold: 2f + 1. Derived from `max_byzantine`.
    pub quorum_threshold: usize,
    /// Commit threshold: 2f + 1. Same as quorum for standard BFT.
    pub commit_threshold: usize,
    /// Dilithium security level: 3 (NIST Level 3). Hardcoded.
    pub dilithium_security_level: u8,
}

impl SafetyParams {
    /// Construct safety parameters from validator count.
    /// All other values are derived deterministically.
    ///
    /// # Arguments
    ///
    /// * `validator_count` - Total number of validators in the committee.
    ///
    /// # Panics
    ///
    /// Panics if `validator_count` is 0.
    pub fn from_validator_count(validator_count: usize) -> Self {
        assert!(validator_count > 0, "Validator count must be positive");
        let max_byzantine = (validator_count - 1) / 3;
        // ceil((n + f + 1) / 2) guarantees quorum intersection for ALL n.
        // Equals 2f+1 when n = 3f+1 (standard BFT: n=4,7,10,100).
        let quorum_threshold = (validator_count + max_byzantine + 1).div_ceil(2);
        Self {
            validator_count,
            max_byzantine,
            quorum_threshold,
            commit_threshold: quorum_threshold,
            dilithium_security_level: 3,
        }
    }
}

/// Liveness parameters (L-set) under SLST classification.
/// AI service can influence these via the typed gRPC interface.
/// Changes to these parameters CANNOT violate safety.
#[derive(Clone, Debug, PartialEq)]
pub struct LivenessParams {
    /// Maximum reputation exponent. Controls how much reputation
    /// influences leader selection. Range: [0.0, 1.0]. Default: 0.5.
    pub alpha_max: f64,
    /// Maximum entropy reduction allowed in bits. Controls the
    /// entropy floor: H_min = log2(n) - h_min_delta. Default: 2.0.
    pub h_min_delta: f64,
    /// Hard floor for consensus timeout. No timeout can be shorter.
    pub timeout_min: Duration,
    /// Hard ceiling for consensus timeout. No timeout can be longer.
    pub timeout_max: Duration,
    /// Starting timeout for first round. Adjusted by AI suggestions
    /// within [timeout_min, timeout_max].
    pub timeout_initial: Duration,
}

impl Default for LivenessParams {
    fn default() -> Self {
        Self {
            alpha_max: 0.5,
            h_min_delta: 2.0,
            timeout_min: Duration::from_secs(1),
            timeout_max: Duration::from_secs(30),
            timeout_initial: Duration::from_secs(5),
        }
    }
}

/// Mode transition configuration for DMC.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeConfig {
    /// Minimum epochs in SAFE mode before recovery is allowed. Default: 10.
    pub recovery_epochs: u64,
    /// Maximum AI inference latency before triggering degradation. Default: 500ms.
    pub t_ai_max: Duration,
    /// Consecutive entropy failures before degradation. Default: 3.
    pub entropy_failure_threshold: u32,
}

impl Default for ModeConfig {
    fn default() -> Self {
        Self {
            recovery_epochs: 10,
            t_ai_max: Duration::from_millis(500),
            entropy_failure_threshold: 3,
        }
    }
}

impl ConsensusConfig {
    /// Create a default configuration for a given validator count.
    ///
    /// # Arguments
    ///
    /// * `validator_count` - Number of validators in the committee.
    pub fn for_validator_count(validator_count: usize) -> Self {
        Self {
            safety: SafetyParams::from_validator_count(validator_count),
            liveness: LivenessParams::default(),
            mode: ModeConfig::default(),
        }
    }
}
