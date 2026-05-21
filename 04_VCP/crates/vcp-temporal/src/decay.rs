//! Trust decay functions for proof freshness (Section 16).
//!
//! A verification proof's trust decays over time according to a
//! configurable decay function. The effective trust at time `now` is:
//!
//! ```text
//! trust(proof, now) = decay(now - issued_at) * base_trust(level)
//! ```
//!
//! ## Decay Functions
//!
//! - **Step**: Full trust until expiry, then zero.
//! - **Linear**: Trust decreases linearly from 1.0 to 0.0 over the validity period.
//! - **Exponential**: `trust = exp(-lambda * elapsed)`, continuous decay.

use vcp_types::errors::VCPError;
use vcp_types::verification_level::VerificationLevel;

/// A decay function type for proof freshness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecayFunction {
    /// Full trust until expiry, then zero.
    Step,
    /// Linear decay from 1.0 to 0.0 over the validity period.
    Linear,
    /// Exponential decay: `exp(-lambda * elapsed_seconds)`.
    Exponential,
}

impl DecayFunction {
    /// Returns the wire code for serialization.
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Step => 0x01,
            Self::Linear => 0x02,
            Self::Exponential => 0x03,
        }
    }

    /// Creates a decay function from its wire code.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` if the code is not recognized.
    pub fn from_u8(code: u8) -> Result<Self, VCPError> {
        match code {
            0x01 => Ok(Self::Step),
            0x02 => Ok(Self::Linear),
            0x03 => Ok(Self::Exponential),
            _ => Err(VCPError::InvalidConfigValue {
                parameter: "decay_function",
                value: format!("0x{code:02X}"),
                min: "0x01".to_string(),
                max: "0x03".to_string(),
            }),
        }
    }

    /// Returns a human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Step => "Step",
            Self::Linear => "Linear",
            Self::Exponential => "Exponential",
        }
    }
}

/// Configuration for trust decay computation.
#[derive(Debug, Clone)]
pub struct DecayConfig {
    /// The decay function type.
    pub decay_function: DecayFunction,
    /// Validity period in seconds (used by Step and Linear).
    pub validity_seconds: u64,
    /// Lambda parameter for exponential decay (per second).
    /// Only used when `decay_function == Exponential`.
    pub lambda: f64,
}

impl DecayConfig {
    /// Creates a step decay config with the given validity period.
    pub fn step(validity_seconds: u64) -> Self {
        Self {
            decay_function: DecayFunction::Step,
            validity_seconds,
            lambda: 0.0,
        }
    }

    /// Creates a linear decay config with the given validity period.
    pub fn linear(validity_seconds: u64) -> Self {
        Self {
            decay_function: DecayFunction::Linear,
            validity_seconds,
            lambda: 0.0,
        }
    }

    /// Creates an exponential decay config with the given lambda.
    ///
    /// `validity_seconds` provides an outer bound for the exponential decay.
    pub fn exponential(lambda: f64, validity_seconds: u64) -> Self {
        Self {
            decay_function: DecayFunction::Exponential,
            validity_seconds,
            lambda,
        }
    }
}

/// Computes the decay factor at a given elapsed time.
///
/// Returns a value in `[0.0, 1.0]` representing the fraction of trust
/// remaining. This is the raw decay factor before multiplying by
/// `base_trust(level)`.
///
/// # Arguments
///
/// * `config` — The decay configuration.
/// * `elapsed_seconds` — Time elapsed since proof issuance.
///
/// # Errors
///
/// - `VCPError::InvalidConfigValue` if `lambda <= 0` for exponential decay.
/// - `VCPError::InvalidConfigValue` if `validity_seconds == 0`.
pub fn compute_decay_factor(
    config: &DecayConfig,
    elapsed_seconds: u64,
) -> Result<f64, VCPError> {
    if config.validity_seconds == 0 && config.decay_function != DecayFunction::Exponential {
        return Err(VCPError::InvalidConfigValue {
            parameter: "validity_seconds",
            value: "0".to_string(),
            min: "1".to_string(),
            max: u64::MAX.to_string(),
        });
    }

    match config.decay_function {
        DecayFunction::Step => {
            if elapsed_seconds <= config.validity_seconds {
                Ok(1.0)
            } else {
                Ok(0.0)
            }
        }
        DecayFunction::Linear => {
            if elapsed_seconds >= config.validity_seconds {
                Ok(0.0)
            } else {
                let fraction = elapsed_seconds as f64 / config.validity_seconds as f64;
                Ok(1.0 - fraction)
            }
        }
        DecayFunction::Exponential => {
            if config.lambda <= 0.0 {
                return Err(VCPError::InvalidConfigValue {
                    parameter: "lambda",
                    value: config.lambda.to_string(),
                    min: "0.0 (exclusive)".to_string(),
                    max: "inf".to_string(),
                });
            }
            // Outer bound check.
            if config.validity_seconds > 0 && elapsed_seconds > config.validity_seconds {
                return Ok(0.0);
            }
            let factor = (-config.lambda * elapsed_seconds as f64).exp();
            Ok(factor.clamp(0.0, 1.0))
        }
    }
}

/// Computes the effective trust of a proof at a given time.
///
/// ```text
/// trust = decay_factor(elapsed) * base_trust(level)
/// ```
///
/// # Arguments
///
/// * `level` — The verification level of the proof.
/// * `config` — The decay configuration.
/// * `elapsed_seconds` — Time since proof issuance.
pub fn compute_trust(
    level: VerificationLevel,
    config: &DecayConfig,
    elapsed_seconds: u64,
) -> Result<f64, VCPError> {
    let decay = compute_decay_factor(config, elapsed_seconds)?;
    Ok(decay * level.base_trust())
}

/// Checks whether a proof is expired.
///
/// # Arguments
///
/// * `issued_at_seconds` — Proof issuance timestamp.
/// * `now_seconds` — Current timestamp.
/// * `validity_seconds` — Maximum validity period.
///
/// # Errors
///
/// Returns `VCPError::ProofExpired` if the proof has exceeded its validity.
pub fn check_freshness(
    issued_at_seconds: u64,
    now_seconds: u64,
    validity_seconds: u64,
) -> Result<(), VCPError> {
    let age = now_seconds.saturating_sub(issued_at_seconds);
    if age > validity_seconds {
        return Err(VCPError::ProofExpired {
            age_seconds: age,
            validity_seconds,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decay_function_roundtrip() {
        for code in [0x01, 0x02, 0x03] {
            let df = DecayFunction::from_u8(code).unwrap();
            assert_eq!(df.as_u8(), code);
        }
    }

    #[test]
    fn decay_function_rejects_invalid() {
        assert!(DecayFunction::from_u8(0x00).is_err());
        assert!(DecayFunction::from_u8(0x04).is_err());
        assert!(DecayFunction::from_u8(0xFF).is_err());
    }

    #[test]
    fn decay_function_labels() {
        assert_eq!(DecayFunction::Step.label(), "Step");
        assert_eq!(DecayFunction::Linear.label(), "Linear");
        assert_eq!(DecayFunction::Exponential.label(), "Exponential");
    }

    // --- Step decay ---

    #[test]
    fn step_decay_within_validity() {
        let config = DecayConfig::step(3600);
        assert_eq!(compute_decay_factor(&config, 0).unwrap(), 1.0);
        assert_eq!(compute_decay_factor(&config, 1800).unwrap(), 1.0);
        assert_eq!(compute_decay_factor(&config, 3600).unwrap(), 1.0); // Boundary inclusive.
    }

    #[test]
    fn step_decay_after_expiry() {
        let config = DecayConfig::step(3600);
        assert_eq!(compute_decay_factor(&config, 3601).unwrap(), 0.0);
        assert_eq!(compute_decay_factor(&config, 7200).unwrap(), 0.0);
    }

    // --- Linear decay ---

    #[test]
    fn linear_decay_at_zero() {
        let config = DecayConfig::linear(1000);
        assert_eq!(compute_decay_factor(&config, 0).unwrap(), 1.0);
    }

    #[test]
    fn linear_decay_at_half() {
        let config = DecayConfig::linear(1000);
        let factor = compute_decay_factor(&config, 500).unwrap();
        assert!((factor - 0.5).abs() < 1e-10);
    }

    #[test]
    fn linear_decay_at_expiry() {
        let config = DecayConfig::linear(1000);
        assert_eq!(compute_decay_factor(&config, 1000).unwrap(), 0.0);
    }

    #[test]
    fn linear_decay_after_expiry() {
        let config = DecayConfig::linear(1000);
        assert_eq!(compute_decay_factor(&config, 2000).unwrap(), 0.0);
    }

    #[test]
    fn linear_decay_quarter() {
        let config = DecayConfig::linear(1000);
        let factor = compute_decay_factor(&config, 250).unwrap();
        assert!((factor - 0.75).abs() < 1e-10);
    }

    // --- Exponential decay ---

    #[test]
    fn exponential_decay_at_zero() {
        let config = DecayConfig::exponential(0.001, 10000);
        let factor = compute_decay_factor(&config, 0).unwrap();
        assert!((factor - 1.0).abs() < 1e-10);
    }

    #[test]
    fn exponential_decay_decreases() {
        let config = DecayConfig::exponential(0.001, 10000);
        let f1 = compute_decay_factor(&config, 100).unwrap();
        let f2 = compute_decay_factor(&config, 500).unwrap();
        let f3 = compute_decay_factor(&config, 1000).unwrap();
        assert!(f1 > f2);
        assert!(f2 > f3);
        assert!(f3 > 0.0);
    }

    #[test]
    fn exponential_decay_known_value() {
        // exp(-0.001 * 1000) = exp(-1) ≈ 0.3679
        let config = DecayConfig::exponential(0.001, 2000);
        let factor = compute_decay_factor(&config, 1000).unwrap();
        assert!((factor - (-1.0f64).exp()).abs() < 1e-10);
    }

    #[test]
    fn exponential_decay_after_validity_bound() {
        let config = DecayConfig::exponential(0.001, 500);
        assert_eq!(compute_decay_factor(&config, 501).unwrap(), 0.0);
    }

    #[test]
    fn exponential_decay_rejects_zero_lambda() {
        let config = DecayConfig::exponential(0.0, 1000);
        assert!(compute_decay_factor(&config, 100).is_err());
    }

    #[test]
    fn exponential_decay_rejects_negative_lambda() {
        let config = DecayConfig::exponential(-0.5, 1000);
        assert!(compute_decay_factor(&config, 100).is_err());
    }

    // --- Trust computation ---

    #[test]
    fn trust_formally_proven_step() {
        let config = DecayConfig::step(3600);
        // L5 base_trust = 0.99
        let trust = compute_trust(VerificationLevel::FormallyProven, &config, 1800).unwrap();
        assert!((trust - 0.99).abs() < 1e-10);
    }

    #[test]
    fn trust_formally_proven_expired() {
        let config = DecayConfig::step(3600);
        let trust = compute_trust(VerificationLevel::FormallyProven, &config, 3601).unwrap();
        assert_eq!(trust, 0.0);
    }

    #[test]
    fn trust_checkpoint_linear_half() {
        let config = DecayConfig::linear(1000);
        // L2 base_trust = 0.6, half decay = 0.5 * 0.6 = 0.3
        let trust = compute_trust(VerificationLevel::CheckpointVerified, &config, 500).unwrap();
        assert!((trust - 0.3).abs() < 1e-10);
    }

    #[test]
    fn trust_self_reported_always_zero() {
        let config = DecayConfig::step(3600);
        // L0 base_trust = 0.0
        let trust = compute_trust(VerificationLevel::SelfReported, &config, 0).unwrap();
        assert_eq!(trust, 0.0);
    }

    // --- Freshness check ---

    #[test]
    fn freshness_within_validity() {
        assert!(check_freshness(1000, 1500, 600).is_ok());
    }

    #[test]
    fn freshness_at_boundary() {
        assert!(check_freshness(1000, 1600, 600).is_ok());
    }

    #[test]
    fn freshness_expired() {
        let result = check_freshness(1000, 1700, 600);
        assert!(result.is_err());
        match result.unwrap_err() {
            VCPError::ProofExpired { age_seconds, validity_seconds } => {
                assert_eq!(age_seconds, 700);
                assert_eq!(validity_seconds, 600);
            }
            e => panic!("unexpected error: {e}"),
        }
    }

    #[test]
    fn freshness_zero_elapsed() {
        assert!(check_freshness(1000, 1000, 600).is_ok());
    }

    #[test]
    fn step_decay_zero_validity_rejected() {
        let config = DecayConfig::step(0);
        assert!(compute_decay_factor(&config, 0).is_err());
    }

    #[test]
    fn linear_decay_zero_validity_rejected() {
        let config = DecayConfig::linear(0);
        assert!(compute_decay_factor(&config, 0).is_err());
    }
}
