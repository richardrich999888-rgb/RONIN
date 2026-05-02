//! Multi-layer physics verification stack.
//!
//! Integrates all physics verification layers into a single composite
//! verification result. Each layer can be independently enabled/disabled
//! based on available data.

use crate::bekenstein;
use crate::entropy_arrow::{self, EntropyMonotonicityResult};
use crate::errors::PhysicsError;
use crate::landauer::{self, LBCCResult, LandauerCertificate, LandauerConfig};
use crate::margolus_levitin::{self, RateConsistencyResult};
use crate::shannon;
use crate::thermodynamic::ThermodynamicSignature;

/// Result of multi-layer physics verification.
#[derive(Debug, Clone)]
pub struct PhysicsVerificationResult {
    // Layer 1: Landauer
    /// LBCC verification result, if available.
    pub lbcc: Option<LBCCResult>,
    /// Whether Landauer verification passed.
    pub landauer_verified: bool,

    // Layer 2: Margolus-Levitin
    /// Rate consistency result, if available.
    pub rate_result: Option<RateConsistencyResult>,
    /// Whether rate verification passed.
    pub rate_verified: bool,

    // Layer 3: Thermodynamic Signature
    /// Thermodynamic signature correlation, if available.
    pub tes_correlation: Option<f64>,
    /// Whether thermal verification passed.
    pub thermal_verified: bool,

    // Layer 4: Entropy Arrow
    /// Entropy monotonicity result, if available.
    pub entropy_result: Option<EntropyMonotonicityResult>,
    /// Whether entropy verification passed.
    pub entropy_verified: bool,

    // Layer 5: Bekenstein
    /// Whether model fits within hardware capacity.
    pub capacity_verified: bool,

    // Layer 6: Shannon
    /// Whether proof size meets minimum requirements.
    pub proof_size_sufficient: bool,

    // Composite
    /// Number of layers that passed verification.
    pub layers_verified: u8,
    /// Number of layers that had data available.
    pub layers_available: u8,
    /// Composite confidence: layers_verified / layers_available.
    pub composite_confidence: f64,
}

/// Input parameters for the physics verification stack.
#[derive(Debug)]
pub struct PhysicsStackInput {
    // Layer 1: Landauer
    /// Landauer certificate, if available.
    pub lbcc_certificate: Option<LandauerCertificate>,
    /// Landauer configuration.
    pub lbcc_config: Option<LandauerConfig>,

    // Layer 2: Margolus-Levitin
    /// Claimed operations count.
    pub claimed_ops: Option<u128>,
    /// Duration in nanoseconds.
    pub duration_ns: Option<u64>,
    /// Energy in joules.
    pub energy_joules: Option<f64>,
    /// Temperature in kelvin.
    pub temperature_kelvin: Option<f64>,

    // Layer 3: Thermodynamic Signature
    /// Expected signature (from registration).
    pub expected_signature: Option<ThermodynamicSignature>,
    /// Actual signature (from current execution).
    pub actual_signature: Option<ThermodynamicSignature>,
    /// Minimum correlation threshold for TES.
    pub tes_min_correlation: f64,

    // Layer 4: Entropy Arrow
    /// Entropy values at checkpoints.
    pub entropy_values: Option<Vec<f64>>,

    // Layer 5: Bekenstein
    /// Model parameter count.
    pub model_params: Option<u64>,
    /// Bits per parameter.
    pub precision_bits: Option<u8>,
    /// Available storage in bytes.
    pub available_storage_bytes: Option<u64>,

    // Layer 6: Shannon
    /// False acceptance probability.
    pub false_accept_prob: Option<f64>,
    /// False rejection probability.
    pub false_reject_prob: Option<f64>,
    /// Actual proof size in bits.
    pub actual_proof_size_bits: Option<u64>,
}

impl Default for PhysicsStackInput {
    fn default() -> Self {
        Self {
            lbcc_certificate: None,
            lbcc_config: None,
            claimed_ops: None,
            duration_ns: None,
            energy_joules: None,
            temperature_kelvin: None,
            expected_signature: None,
            actual_signature: None,
            tes_min_correlation: 0.7,
            entropy_values: None,
            model_params: None,
            precision_bits: None,
            available_storage_bytes: None,
            false_accept_prob: None,
            false_reject_prob: None,
            actual_proof_size_bits: None,
        }
    }
}

/// Run all available physics verification layers.
///
/// Each layer is independently verified based on available data.
/// The composite confidence is the ratio of passed layers to available layers.
pub fn verify_physics_stack(
    input: &PhysicsStackInput,
) -> Result<PhysicsVerificationResult, PhysicsError> {
    let mut layers_verified: u8 = 0;
    let mut layers_available: u8 = 0;

    // Layer 1: Landauer
    let mut lbcc = None;
    let mut landauer_verified = false;
    if let (Some(cert), Some(config)) = (&input.lbcc_certificate, &input.lbcc_config) {
        layers_available += 1;
        match landauer::verify_lbcc(cert, config) {
            Ok(result) => {
                landauer_verified = result.landauer_consistent && !result.substitution_detected;
                if landauer_verified {
                    layers_verified += 1;
                }
                lbcc = Some(result);
            }
            Err(_) => {
                // Landauer violation — verification fails
            }
        }
    }

    // Layer 2: Margolus-Levitin
    let mut rate_result = None;
    let mut rate_verified = false;
    if let (Some(ops), Some(dur), Some(energy), Some(temp)) = (
        input.claimed_ops,
        input.duration_ns,
        input.energy_joules,
        input.temperature_kelvin,
    ) {
        layers_available += 1;
        match margolus_levitin::verify_rate_consistency(ops, dur, energy, temp) {
            Ok(result) => {
                rate_verified = result.consistent;
                if rate_verified {
                    layers_verified += 1;
                }
                rate_result = Some(result);
            }
            Err(_) => {
                // Rate verification error — fails
            }
        }
    }

    // Layer 3: Thermodynamic Signature
    let mut tes_correlation = None;
    let mut thermal_verified = false;
    if let (Some(expected), Some(actual)) =
        (&input.expected_signature, &input.actual_signature)
    {
        layers_available += 1;
        match crate::thermodynamic::compare_signatures(expected, actual) {
            Ok(corr) => {
                tes_correlation = Some(corr);
                thermal_verified = corr >= input.tes_min_correlation;
                if thermal_verified {
                    layers_verified += 1;
                }
            }
            Err(_) => {
                // Comparison error — fails
            }
        }
    }

    // Layer 4: Entropy Arrow
    let mut entropy_result = None;
    let mut entropy_verified = false;
    if let Some(values) = &input.entropy_values {
        layers_available += 1;
        match entropy_arrow::verify_entropy_monotonicity(values) {
            Ok(result) => {
                entropy_verified = result.is_monotonic;
                if entropy_verified {
                    layers_verified += 1;
                }
                entropy_result = Some(result);
            }
            Err(_) => {
                // Entropy verification error — fails
            }
        }
    }

    // Layer 5: Bekenstein
    let mut capacity_verified = false;
    if let (Some(params), Some(bits), Some(storage)) = (
        input.model_params,
        input.precision_bits,
        input.available_storage_bytes,
    ) {
        layers_available += 1;
        let required = bekenstein::compute_required_bits(params, bits);
        capacity_verified = bekenstein::verify_capacity(required, storage);
        if capacity_verified {
            layers_verified += 1;
        }
    }

    // Layer 6: Shannon
    let mut proof_size_sufficient = false;
    if let (Some(p_fa), Some(p_fr), Some(actual_size)) = (
        input.false_accept_prob,
        input.false_reject_prob,
        input.actual_proof_size_bits,
    ) {
        layers_available += 1;
        match shannon::compute_min_proof_size(p_fa, p_fr) {
            Ok(min_size) => {
                proof_size_sufficient = actual_size >= min_size;
                if proof_size_sufficient {
                    layers_verified += 1;
                }
            }
            Err(_) => {
                // Shannon computation error — fails
            }
        }
    }

    let composite_confidence = if layers_available > 0 {
        layers_verified as f64 / layers_available as f64
    } else {
        0.0
    };

    Ok(PhysicsVerificationResult {
        lbcc,
        landauer_verified,
        rate_result,
        rate_verified,
        tes_correlation,
        thermal_verified,
        entropy_result,
        entropy_verified,
        capacity_verified,
        proof_size_sufficient,
        layers_verified,
        layers_available,
        composite_confidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::landauer::{EnergyMeasurementMethod, LandauerConfig};
    use crate::thermodynamic::PowerSample;
    use vcp_types::identifiers::{AgentId, ExecutionId};

    fn test_agent_id() -> AgentId {
        AgentId::new([1u8; 32]).expect("non-zero test agent ID")
    }

    fn test_execution_id() -> ExecutionId {
        ExecutionId::new([2u8; 32]).expect("non-zero test execution ID")
    }

    fn valid_certificate() -> LandauerCertificate {
        let ops = landauer::compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let floor = crate::constants::BOLTZMANN_K * 340.0 * crate::constants::LN_2 * ops as f64;
        LandauerCertificate {
            certificate_id: [0u8; 32],
            execution_id: test_execution_id(),
            agent_id: test_agent_id(),
            claimed_model_params: 70_000_000_000,
            claimed_precision_bits: 16,
            claimed_sequence_length: 2048,
            claimed_irrev_ops: ops,
            measured_energy_joules: 75.0,
            operating_temperature_kelvin: 340.0,
            measurement_uncertainty_joules: 0.0,
            measurement_method: EnergyMeasurementMethod::Mock,
            landauer_floor_joules: floor,
            energy_ratio: 75.0 / floor,
            landauer_consistent: true,
            expected_energy_range: (50.0, 100.0),
            substitution_detected: false,
            created_at: 1_000_000,
        }
    }

    fn valid_config() -> LandauerConfig {
        LandauerConfig {
            min_energy_ratio: 1.0,
            expected_energy_min: 50.0,
            expected_energy_max: 100.0,
            substitution_threshold: 0.5,
            operating_temperature_kelvin: 340.0,
        }
    }

    fn make_signature(watts: f64) -> ThermodynamicSignature {
        let samples: Vec<PowerSample> = (0..50)
            .map(|i| PowerSample {
                timestamp_ns: i as u64 * 20_000_000,
                watts: watts + (i as f64).sin() * 10.0,
            })
            .collect();
        crate::thermodynamic::build_signature(test_execution_id(), samples, 50).unwrap()
    }

    #[test]
    fn all_layers_pass() {
        let cert = valid_certificate();
        let config = valid_config();
        let sig = make_signature(100.0);

        let input = PhysicsStackInput {
            lbcc_certificate: Some(cert),
            lbcc_config: Some(config),
            claimed_ops: Some(1000),
            duration_ns: Some(1_000_000_000),
            energy_joules: Some(100.0),
            temperature_kelvin: Some(300.0),
            expected_signature: Some(sig.clone()),
            actual_signature: Some(sig),
            tes_min_correlation: 0.7,
            entropy_values: Some(vec![1.0, 2.0, 3.0, 4.0]),
            model_params: Some(70_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(150_000_000_000),
            false_accept_prob: Some(2.0_f64.powi(-128)),
            false_reject_prob: Some(2.0_f64.powi(-128)),
            actual_proof_size_bits: Some(512),
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 6);
        assert_eq!(result.layers_verified, 6);
        assert!((result.composite_confidence - 1.0).abs() < f64::EPSILON);
        assert!(result.landauer_verified);
        assert!(result.rate_verified);
        assert!(result.thermal_verified);
        assert!(result.entropy_verified);
        assert!(result.capacity_verified);
        assert!(result.proof_size_sufficient);
    }

    #[test]
    fn landauer_fails_energy_too_low() {
        let mut cert = valid_certificate();
        cert.measured_energy_joules = 5.0; // Below expected_min * 0.5 = 25.0
        let config = valid_config();

        let input = PhysicsStackInput {
            lbcc_certificate: Some(cert),
            lbcc_config: Some(config),
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 1);
        // Substitution detected → landauer_verified = false
        assert!(!result.landauer_verified);
        assert!(result.composite_confidence < 1.0);
    }

    #[test]
    fn only_some_layers_available() {
        // Only entropy and capacity layers
        let input = PhysicsStackInput {
            entropy_values: Some(vec![1.0, 2.0, 3.0]),
            model_params: Some(7_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(50_000_000_000),
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 2);
        assert_eq!(result.layers_verified, 2);
        assert!((result.composite_confidence - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn entropy_violation_reduces_confidence() {
        let input = PhysicsStackInput {
            entropy_values: Some(vec![5.0, 3.0, 4.0]), // Violation: 3.0 < 5.0
            model_params: Some(7_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(50_000_000_000),
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 2);
        assert!(!result.entropy_verified);
        assert_eq!(result.layers_verified, 1); // Only capacity passes
        assert!((result.composite_confidence - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn substitution_detected_reduces_confidence() {
        let mut cert = valid_certificate();
        cert.measured_energy_joules = 10.0; // Far below expected 50–100
        let config = valid_config();

        let input = PhysicsStackInput {
            lbcc_certificate: Some(cert),
            lbcc_config: Some(config),
            entropy_values: Some(vec![1.0, 2.0, 3.0]),
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 2);
        // Landauer passes (above physics floor) but substitution detected
        assert!(!result.landauer_verified);
        assert!(result.entropy_verified);
        assert_eq!(result.layers_verified, 1);
        assert!((result.composite_confidence - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn no_layers_available() {
        let input = PhysicsStackInput::default();
        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 0);
        assert_eq!(result.layers_verified, 0);
        assert_eq!(result.composite_confidence, 0.0);
    }

    #[test]
    fn capacity_insufficient_fails_layer() {
        let input = PhysicsStackInput {
            model_params: Some(70_000_000_000),
            precision_bits: Some(16),
            available_storage_bytes: Some(100_000_000_000), // 100GB < 140GB needed
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 1);
        assert!(!result.capacity_verified);
        assert_eq!(result.layers_verified, 0);
    }

    #[test]
    fn proof_size_insufficient_fails_layer() {
        let input = PhysicsStackInput {
            false_accept_prob: Some(2.0_f64.powi(-128)),
            false_reject_prob: Some(2.0_f64.powi(-128)),
            actual_proof_size_bits: Some(128), // Need 256, only have 128
            ..PhysicsStackInput::default()
        };

        let result = verify_physics_stack(&input).unwrap();
        assert_eq!(result.layers_available, 1);
        assert!(!result.proof_size_sufficient);
        assert_eq!(result.layers_verified, 0);
    }
}
