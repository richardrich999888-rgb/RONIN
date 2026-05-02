//! VCP protocol configuration.
//!
//! `VCPConfig` contains ALL protocol parameters with explicit values.
//! There are NO default values — every parameter must be provided at
//! construction time. This prevents silent misconfiguration.
//!
//! ## Design Rationale
//!
//! Default values in verification protocols are a security footgun:
//! an operator might unknowingly run with weak parameters. By forcing
//! explicit construction, we guarantee that every deployment has been
//! consciously configured.

use crate::canonical_float::CAPPrecision;
use crate::errors::VCPError;
use crate::verification_level::VerificationLevel;

/// Complete VCP protocol configuration.
///
/// All parameters are explicit — no defaults. Use `VCPConfig::new()` with
/// a builder-like validation pattern.
///
/// # Parameters
///
/// - Commitment: domain restrictions, hash algorithm selection.
/// - Canonical arithmetic: precision level for all computations.
/// - CognoPrint: number of probes, distance thresholds, layer selection.
/// - Checkpoint: minimum entropy per step, spot-check fraction, Merkle depth.
/// - Temporal: minimum TSA count, timestamp tolerance, decay function.
/// - DVP: KL divergence threshold, Spearman correlation threshold.
/// - Physics: temperature, energy monitoring parameters.
/// - Cascade: maximum chain depth.
/// - Wire: maximum frame size, protocol version.
#[derive(Debug, Clone, PartialEq)]
pub struct VCPConfig {
    // --- Verification ---
    /// Minimum acceptable verification level.
    pub min_verification_level: VerificationLevel,

    // --- Canonical Arithmetic ---
    /// Default precision for canonical float conversions.
    pub cap_precision: CAPPrecision,

    // --- CognoPrint ---
    /// Number of random probes per CognoPrint challenge.
    pub cognoprint_num_probes: u32,
    /// Maximum Mahalanobis distance for CognoPrint acceptance.
    pub cognoprint_distance_threshold: f64,
    /// Minimum confidence (1 - p_value) for CognoPrint acceptance.
    pub cognoprint_min_confidence: f64,

    // --- Checkpoint ---
    /// Minimum entropy delta per checkpoint step (discrete units).
    pub checkpoint_min_entropy_per_step: u64,
    /// Fraction of checkpoints to spot-check (0.0 to 1.0).
    pub checkpoint_spot_check_fraction: f64,
    /// Maximum Merkle tree depth (limits proof size).
    pub checkpoint_max_merkle_depth: u32,

    // --- Temporal ---
    /// Minimum number of independent TSA timestamps per anchor.
    pub temporal_min_tsa_count: usize,
    /// Maximum allowed spread between TSA timestamps (milliseconds).
    pub temporal_timestamp_tolerance_ms: u64,
    /// Proof validity duration (milliseconds).
    pub temporal_proof_validity_ms: u64,

    // --- DVP ---
    /// Maximum KL divergence for DVP acceptance.
    pub dvp_kl_threshold: f64,
    /// Minimum Spearman rank correlation for DVP acceptance.
    pub dvp_spearman_threshold: f64,
    /// Number of re-executions for DVP.
    pub dvp_num_executions: u32,
    /// Maximum per-element deviation for DVP.
    pub dvp_max_deviation: f64,

    // --- Physics ---
    /// Ambient temperature for Landauer bound computation (Kelvin).
    pub physics_temperature_kelvin: f64,
    /// Energy monitoring sample rate (Hz).
    pub physics_energy_sample_rate_hz: f64,
    /// Model substitution detection threshold (ratio of measured/expected).
    pub physics_substitution_threshold: f64,

    // --- Cascade ---
    /// Maximum number of hops in a verification cascade.
    pub cascade_max_depth: u32,

    // --- Wire ---
    /// Maximum frame payload size (bytes).
    pub wire_max_frame_size: u32,
    /// Protocol version.
    pub wire_protocol_version: u16,
}

impl VCPConfig {
    /// Validates the configuration and returns it if all parameters are in valid ranges.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidConfigValue` for any out-of-range parameter.
    pub fn validate(self) -> Result<Self, VCPError> {
        Self::check_range_f64("cognoprint_distance_threshold", self.cognoprint_distance_threshold, 0.0, 1e6)?;
        Self::check_range_f64("cognoprint_min_confidence", self.cognoprint_min_confidence, 0.0, 1.0)?;
        Self::check_range_f64("checkpoint_spot_check_fraction", self.checkpoint_spot_check_fraction, 0.0, 1.0)?;
        Self::check_range_f64("dvp_kl_threshold", self.dvp_kl_threshold, 0.0, 1e6)?;
        Self::check_range_f64("dvp_spearman_threshold", self.dvp_spearman_threshold, -1.0, 1.0)?;
        Self::check_range_f64("dvp_max_deviation", self.dvp_max_deviation, 0.0, 1e6)?;
        Self::check_range_f64("physics_temperature_kelvin", self.physics_temperature_kelvin, 0.001, 1e6)?;
        Self::check_range_f64("physics_energy_sample_rate_hz", self.physics_energy_sample_rate_hz, 0.001, 1e9)?;
        Self::check_range_f64("physics_substitution_threshold", self.physics_substitution_threshold, 0.0, 1.0)?;

        if self.cognoprint_num_probes == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "cognoprint_num_probes",
                value: "0".to_string(),
                min: "1".to_string(),
                max: u32::MAX.to_string(),
            });
        }

        if self.checkpoint_max_merkle_depth == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "checkpoint_max_merkle_depth",
                value: "0".to_string(),
                min: "1".to_string(),
                max: u32::MAX.to_string(),
            });
        }

        if self.temporal_min_tsa_count == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "temporal_min_tsa_count",
                value: "0".to_string(),
                min: "1".to_string(),
                max: usize::MAX.to_string(),
            });
        }

        if self.dvp_num_executions == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "dvp_num_executions",
                value: "0".to_string(),
                min: "1".to_string(),
                max: u32::MAX.to_string(),
            });
        }

        if self.cascade_max_depth == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "cascade_max_depth",
                value: "0".to_string(),
                min: "1".to_string(),
                max: u32::MAX.to_string(),
            });
        }

        if self.wire_max_frame_size == 0 {
            return Err(VCPError::InvalidConfigValue {
                parameter: "wire_max_frame_size",
                value: "0".to_string(),
                min: "1".to_string(),
                max: u32::MAX.to_string(),
            });
        }

        Ok(self)
    }

    fn check_range_f64(
        parameter: &'static str,
        value: f64,
        min: f64,
        max: f64,
    ) -> Result<(), VCPError> {
        if value.is_nan() || value < min || value > max {
            return Err(VCPError::InvalidConfigValue {
                parameter,
                value: value.to_string(),
                min: min.to_string(),
                max: max.to_string(),
            });
        }
        Ok(())
    }
}

/// Creates a well-known test configuration with conservative parameters.
///
/// This is intended ONLY for unit and integration tests. Production
/// deployments MUST construct `VCPConfig` with parameters appropriate
/// for their threat model.
#[cfg(any(test, feature = "test-config"))]
pub fn test_config() -> VCPConfig {
    VCPConfig {
        min_verification_level: VerificationLevel::CommitmentBound,
        cap_precision: CAPPrecision::High,
        cognoprint_num_probes: 10,
        cognoprint_distance_threshold: 3.0,
        cognoprint_min_confidence: 0.95,
        checkpoint_min_entropy_per_step: 100,
        checkpoint_spot_check_fraction: 0.1,
        checkpoint_max_merkle_depth: 20,
        temporal_min_tsa_count: 2,
        temporal_timestamp_tolerance_ms: 5000,
        temporal_proof_validity_ms: 3_600_000, // 1 hour
        dvp_kl_threshold: 0.01,
        dvp_spearman_threshold: 0.95,
        dvp_num_executions: 3,
        dvp_max_deviation: 0.001,
        physics_temperature_kelvin: 300.0,
        physics_energy_sample_rate_hz: 100.0,
        physics_substitution_threshold: 0.5,
        cascade_max_depth: 10,
        wire_max_frame_size: 16 * 1024 * 1024, // 16 MiB
        wire_protocol_version: 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_validates() {
        let config = test_config();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn config_rejects_zero_probes() {
        let mut config = test_config();
        config.cognoprint_num_probes = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_nan_threshold() {
        let mut config = test_config();
        config.cognoprint_distance_threshold = f64::NAN;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_out_of_range_confidence() {
        let mut config = test_config();
        config.cognoprint_min_confidence = 1.5;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_negative_temperature() {
        let mut config = test_config();
        config.physics_temperature_kelvin = -1.0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_zero_cascade_depth() {
        let mut config = test_config();
        config.cascade_max_depth = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_zero_frame_size() {
        let mut config = test_config();
        config.wire_max_frame_size = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_zero_tsa_count() {
        let mut config = test_config();
        config.temporal_min_tsa_count = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_zero_dvp_executions() {
        let mut config = test_config();
        config.dvp_num_executions = 0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_rejects_spearman_out_of_range() {
        let mut config = test_config();
        config.dvp_spearman_threshold = 2.0;
        assert!(config.validate().is_err());
    }

    #[test]
    fn config_clone_preserves_values() {
        let config = test_config();
        let cloned = config.clone();
        assert_eq!(config, cloned);
    }
}
