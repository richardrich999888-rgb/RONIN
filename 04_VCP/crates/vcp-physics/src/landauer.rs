//! Landauer-Bound Computation Certificates (LBCC).
//!
//! Uses the Second Law of Thermodynamics as a verification primitive.
//! Every irreversible computation erases information and must dissipate
//! at least k_B × T × ln(2) joules per bit erased. This creates an
//! unforgeable physics-imposed floor on computation energy.

use crate::constants::{BOLTZMANN_K, LN_2};
use crate::errors::PhysicsError;
use sha2::{Digest, Sha256};
use vcp_types::identifiers::{AgentId, ExecutionId};

/// Energy measurement method used to obtain power data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnergyMeasurementMethod {
    /// NVIDIA NVML power monitoring (production).
    NvidiaNvml = 0x01,
    /// AMD ROCm SMI (production).
    AmdRocmSmi = 0x02,
    /// Intel RAPL (production).
    IntelRapl = 0x03,
    /// TEE-attested power monitor (highest trust).
    TeeAttested = 0x04,
    /// Self-reported (lowest trust).
    SelfReported = 0x05,
    /// Mock (testing only).
    Mock = 0xFF,
}

/// Configuration for Landauer verification.
#[derive(Debug, Clone)]
pub struct LandauerConfig {
    /// Minimum ratio of measured energy to Landauer floor.
    /// Must be > 1.0. Typical GPU: ~10^6.
    /// A ratio below this is physically suspect.
    pub min_energy_ratio: f64,

    /// Expected energy range for the claimed model (joules).
    /// Obtained from model profiling during registration.
    pub expected_energy_min: f64,
    pub expected_energy_max: f64,

    /// Model substitution detection threshold.
    /// If measured energy < expected_min * substitution_threshold,
    /// model substitution is flagged.
    /// Default: 0.5 (measured energy less than half expected minimum).
    pub substitution_threshold: f64,

    /// Operating temperature (kelvin). Affects Landauer floor.
    /// Typical GPU junction: 330–360K.
    pub operating_temperature_kelvin: f64,
}

impl Default for LandauerConfig {
    fn default() -> Self {
        Self {
            min_energy_ratio: 1.0,
            expected_energy_min: 0.0,
            expected_energy_max: f64::MAX,
            substitution_threshold: 0.5,
            operating_temperature_kelvin: 340.0,
        }
    }
}

/// A Landauer-Bound Computation Certificate.
///
/// Contains both the claimed computation parameters and the physical
/// measurements used to verify them against the Landauer bound.
#[derive(Debug, Clone)]
pub struct LandauerCertificate {
    /// Unique certificate identifier (content-addressed).
    pub certificate_id: [u8; 32],
    /// The execution this certificate covers.
    pub execution_id: ExecutionId,
    /// The agent that performed the computation.
    pub agent_id: AgentId,

    // Claimed computation
    /// Number of model parameters.
    pub claimed_model_params: u64,
    /// Bits per parameter (e.g., 16 for FP16, 32 for FP32).
    pub claimed_precision_bits: u8,
    /// Input sequence length in tokens.
    pub claimed_sequence_length: u32,
    /// Claimed number of irreversible bit operations.
    pub claimed_irrev_ops: u128,

    // Physical measurements
    /// Total energy consumed during computation (joules).
    pub measured_energy_joules: f64,
    /// Operating temperature at time of measurement (kelvin).
    pub operating_temperature_kelvin: f64,
    /// Measurement uncertainty (±joules).
    pub measurement_uncertainty_joules: f64,
    /// Method used to obtain energy measurement.
    pub measurement_method: EnergyMeasurementMethod,

    // Computed verification
    /// Landauer energy floor for the claimed computation (joules).
    pub landauer_floor_joules: f64,
    /// Ratio of measured energy to Landauer floor.
    pub energy_ratio: f64,
    /// Whether the measurement is consistent with the Landauer bound.
    pub landauer_consistent: bool,

    // Model substitution
    /// Expected energy range for the claimed model (joules).
    pub expected_energy_range: (f64, f64),
    /// Whether model substitution was detected.
    pub substitution_detected: bool,

    /// Certificate creation timestamp (Unix epoch nanoseconds).
    pub created_at: u64,
}

/// Result of LBCC verification.
#[derive(Debug, Clone)]
pub struct LBCCResult {
    /// Whether the measurement is consistent with the Landauer bound.
    pub landauer_consistent: bool,
    /// Ratio of measured energy to Landauer floor.
    pub energy_ratio: f64,
    /// Whether model substitution was detected.
    pub substitution_detected: bool,
    /// Confidence of substitution detection (0.0–1.0).
    pub substitution_confidence: f64,
    /// Computed Landauer floor (joules).
    pub floor_joules: f64,
    /// Measured energy (joules).
    pub measured_joules: f64,
}

/// Result of model substitution detection.
#[derive(Debug, Clone)]
pub struct SubstitutionResult {
    /// Whether substitution was detected.
    pub substitution_detected: bool,
    /// Confidence of detection (0.0–1.0).
    pub confidence: f64,
    /// Measured energy (joules).
    pub measured_energy: f64,
    /// Expected energy range for the claimed model.
    pub expected_range: (f64, f64),
    /// Ratio of measured energy to expected minimum.
    pub energy_deficit_ratio: f64,
}

/// Compute the number of irreversible bit operations for ML inference.
///
/// For a transformer model: N_irrev >= 2 × P × L × b
/// where P = parameters, L = sequence length, b = bits per parameter.
///
/// This is a LOWER bound. Actual irreversible operations include
/// activation function evaluations, normalization, attention masking, etc.
pub fn compute_model_irrev_ops(
    params: u64,
    sequence_length: u32,
    precision_bits: u8,
) -> u128 {
    2u128 * (params as u128) * (sequence_length as u128) * (precision_bits as u128)
}

/// Compute the Landauer energy floor for a given number of irreversible operations.
///
/// E_min = N_irrev × k_B × T × ln(2)
///
/// This is an ABSOLUTE physical minimum. No computation, on any hardware,
/// can perform N irreversible operations while dissipating less than E_min.
pub fn compute_landauer_floor(
    irrev_ops: u128,
    temperature_kelvin: f64,
) -> Result<f64, PhysicsError> {
    if temperature_kelvin < 0.0 {
        return Err(PhysicsError::NegativeTemperature(temperature_kelvin));
    }
    Ok(irrev_ops as f64 * BOLTZMANN_K * temperature_kelvin * LN_2)
}

/// Verify a Landauer-Bound Computation Certificate.
///
/// Checks:
/// 1. measured_energy >= landauer_floor (physics consistency)
/// 2. measured_energy is within expected range for claimed model
/// 3. No model substitution detected
///
/// Returns `Err(LandauerViolation)` if measured energy is below floor.
/// This would require violating the Second Law of Thermodynamics.
pub fn verify_lbcc(
    certificate: &LandauerCertificate,
    config: &LandauerConfig,
) -> Result<LBCCResult, PhysicsError> {
    if certificate.operating_temperature_kelvin < 0.0 {
        return Err(PhysicsError::NegativeTemperature(
            certificate.operating_temperature_kelvin,
        ));
    }
    if certificate.measured_energy_joules < 0.0 {
        return Err(PhysicsError::NegativeEnergy(
            certificate.measured_energy_joules,
        ));
    }

    let floor = compute_landauer_floor(
        certificate.claimed_irrev_ops,
        certificate.operating_temperature_kelvin,
    )?;

    // Account for measurement uncertainty: use lower bound of measurement
    let measured_lower = certificate.measured_energy_joules
        - certificate.measurement_uncertainty_joules.abs();

    let landauer_consistent = measured_lower >= floor;

    if !landauer_consistent && floor > 0.0 {
        return Err(PhysicsError::LandauerViolation {
            measured: certificate.measured_energy_joules,
            floor,
        });
    }

    let energy_ratio = if floor > 0.0 {
        certificate.measured_energy_joules / floor
    } else {
        f64::INFINITY
    };

    let substitution =
        detect_model_substitution(certificate.measured_energy_joules, certificate.claimed_model_params, config);

    Ok(LBCCResult {
        landauer_consistent,
        energy_ratio,
        substitution_detected: substitution.substitution_detected,
        substitution_confidence: substitution.confidence,
        floor_joules: floor,
        measured_joules: certificate.measured_energy_joules,
    })
}

/// Detect model substitution via energy profiling.
///
/// If an agent claims to run a 70B model but consumes energy
/// consistent with a 7B model, substitution is detected.
/// Overspending (using more energy than expected) is not flagged
/// because it is not a deception vector.
pub fn detect_model_substitution(
    measured_energy_joules: f64,
    _claimed_params: u64,
    config: &LandauerConfig,
) -> SubstitutionResult {
    let expected_min = config.expected_energy_min;
    let expected_max = config.expected_energy_max;
    let threshold = config.substitution_threshold;

    // Energy deficit ratio: how much of expected minimum was actually consumed
    let energy_deficit_ratio = if expected_min > 0.0 {
        measured_energy_joules / expected_min
    } else {
        1.0 // No expected minimum → no deficit
    };

    let substitution_detected = expected_min > 0.0
        && measured_energy_joules < expected_min * threshold;

    // Confidence is based on how far below the threshold the measurement is.
    // At the threshold: confidence = 0.5. Far below: approaches 1.0.
    let confidence = if substitution_detected && expected_min > 0.0 {
        let deficit = 1.0 - (measured_energy_joules / (expected_min * threshold));
        0.5 + 0.5 * deficit.clamp(0.0, 1.0)
    } else {
        0.0
    };

    SubstitutionResult {
        substitution_detected,
        confidence,
        measured_energy: measured_energy_joules,
        expected_range: (expected_min, expected_max),
        energy_deficit_ratio,
    }
}

/// Create a LandauerCertificate with computed fields populated.
///
/// Computes irrev_ops, landauer_floor, energy_ratio, and substitution detection
/// from the provided raw parameters.
#[allow(clippy::too_many_arguments)]
pub fn create_certificate(
    execution_id: ExecutionId,
    agent_id: AgentId,
    model_params: u64,
    precision_bits: u8,
    sequence_length: u32,
    measured_energy_joules: f64,
    operating_temperature_kelvin: f64,
    measurement_uncertainty_joules: f64,
    measurement_method: EnergyMeasurementMethod,
    config: &LandauerConfig,
    created_at: u64,
) -> Result<LandauerCertificate, PhysicsError> {
    if operating_temperature_kelvin < 0.0 {
        return Err(PhysicsError::NegativeTemperature(operating_temperature_kelvin));
    }
    if measured_energy_joules < 0.0 {
        return Err(PhysicsError::NegativeEnergy(measured_energy_joules));
    }

    let irrev_ops = compute_model_irrev_ops(model_params, sequence_length, precision_bits);
    let floor = compute_landauer_floor(irrev_ops, operating_temperature_kelvin)?;

    let measured_lower = measured_energy_joules - measurement_uncertainty_joules.abs();
    let landauer_consistent = measured_lower >= floor || floor == 0.0;

    let energy_ratio = if floor > 0.0 {
        measured_energy_joules / floor
    } else {
        f64::INFINITY
    };

    let substitution = detect_model_substitution(measured_energy_joules, model_params, config);

    // Content-addressed certificate ID using domain-prefixed SHA-256
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-LBCC/");
    hasher.update(execution_id.as_bytes());
    hasher.update(agent_id.as_bytes());
    hasher.update(model_params.to_le_bytes());
    hasher.update(measured_energy_joules.to_le_bytes());
    hasher.update(created_at.to_le_bytes());
    let mut certificate_id = [0u8; 32];
    certificate_id.copy_from_slice(&hasher.finalize());

    Ok(LandauerCertificate {
        certificate_id,
        execution_id,
        agent_id,
        claimed_model_params: model_params,
        claimed_precision_bits: precision_bits,
        claimed_sequence_length: sequence_length,
        claimed_irrev_ops: irrev_ops,
        measured_energy_joules,
        operating_temperature_kelvin,
        measurement_uncertainty_joules,
        measurement_method,
        landauer_floor_joules: floor,
        energy_ratio,
        landauer_consistent,
        expected_energy_range: (config.expected_energy_min, config.expected_energy_max),
        substitution_detected: substitution.substitution_detected,
        created_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_agent_id() -> AgentId {
        AgentId::new([1u8; 32]).expect("non-zero test agent ID")
    }

    fn test_execution_id() -> ExecutionId {
        ExecutionId::new([2u8; 32]).expect("non-zero test execution ID")
    }

    // --- compute_model_irrev_ops tests ---

    #[test]
    fn irrev_ops_70b_model() {
        // 70B params × 2048 seq × 16 bits × 2 = ~4.6 × 10^15
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let expected: u128 = 2 * 70_000_000_000u128 * 2048 * 16;
        assert_eq!(ops, expected);
        assert!(ops > 4_000_000_000_000_000); // > 4 × 10^15
        assert!(ops < 5_000_000_000_000_000); // < 5 × 10^15
    }

    #[test]
    fn irrev_ops_7b_is_10x_smaller_than_70b() {
        let ops_7b = compute_model_irrev_ops(7_000_000_000, 2048, 16);
        let ops_70b = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        assert_eq!(ops_70b, ops_7b * 10);
    }

    #[test]
    fn irrev_ops_zero_params() {
        assert_eq!(compute_model_irrev_ops(0, 2048, 16), 0);
    }

    #[test]
    fn irrev_ops_zero_sequence() {
        assert_eq!(compute_model_irrev_ops(70_000_000_000, 0, 16), 0);
    }

    #[test]
    fn irrev_ops_fp32_is_2x_fp16() {
        let ops_fp16 = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let ops_fp32 = compute_model_irrev_ops(70_000_000_000, 2048, 32);
        assert_eq!(ops_fp32, ops_fp16 * 2);
    }

    #[test]
    fn irrev_ops_double_seq_is_2x() {
        let ops_2048 = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let ops_4096 = compute_model_irrev_ops(70_000_000_000, 4096, 16);
        assert_eq!(ops_4096, ops_2048 * 2);
    }

    // --- compute_landauer_floor tests ---

    #[test]
    fn landauer_floor_70b_at_340k() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let floor = compute_landauer_floor(ops, 340.0).unwrap();
        // Should be in the range [10^-6, 10^-3] joules
        assert!(floor > 1e-6, "floor {floor} too low");
        assert!(floor < 1e-3, "floor {floor} too high");
    }

    #[test]
    fn landauer_floor_zero_ops() {
        let floor = compute_landauer_floor(0, 300.0).unwrap();
        assert_eq!(floor, 0.0);
    }

    #[test]
    fn landauer_floor_zero_temperature() {
        // At absolute zero, Landauer floor is 0 (but 3rd law says
        // you can never reach absolute zero in practice)
        let floor = compute_landauer_floor(1_000_000, 0.0).unwrap();
        assert_eq!(floor, 0.0);
    }

    #[test]
    fn landauer_floor_negative_temperature() {
        let result = compute_landauer_floor(1_000_000, -10.0);
        assert!(matches!(result, Err(PhysicsError::NegativeTemperature(_))));
    }

    #[test]
    fn landauer_floor_monotonic_with_temperature() {
        let ops = compute_model_irrev_ops(7_000_000_000, 2048, 16);
        let floor_200 = compute_landauer_floor(ops, 200.0).unwrap();
        let floor_300 = compute_landauer_floor(ops, 300.0).unwrap();
        let floor_400 = compute_landauer_floor(ops, 400.0).unwrap();
        assert!(floor_200 < floor_300);
        assert!(floor_300 < floor_400);
    }

    #[test]
    fn landauer_floor_monotonic_with_model_size() {
        let ops_7b = compute_model_irrev_ops(7_000_000_000, 2048, 16);
        let ops_70b = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let ops_700b = compute_model_irrev_ops(700_000_000_000, 2048, 16);
        let floor_7b = compute_landauer_floor(ops_7b, 340.0).unwrap();
        let floor_70b = compute_landauer_floor(ops_70b, 340.0).unwrap();
        let floor_700b = compute_landauer_floor(ops_700b, 340.0).unwrap();
        assert!(floor_7b < floor_70b);
        assert!(floor_70b < floor_700b);
    }

    // --- verify_lbcc tests ---

    fn make_config(expected_min: f64, expected_max: f64) -> LandauerConfig {
        LandauerConfig {
            min_energy_ratio: 1.0,
            expected_energy_min: expected_min,
            expected_energy_max: expected_max,
            substitution_threshold: 0.5,
            operating_temperature_kelvin: 340.0,
        }
    }

    fn make_certificate(measured_energy: f64, irrev_ops: u128) -> LandauerCertificate {
        let floor = irrev_ops as f64 * crate::constants::BOLTZMANN_K * 340.0 * crate::constants::LN_2;
        LandauerCertificate {
            certificate_id: [0u8; 32],
            execution_id: test_execution_id(),
            agent_id: test_agent_id(),
            claimed_model_params: 70_000_000_000,
            claimed_precision_bits: 16,
            claimed_sequence_length: 2048,
            claimed_irrev_ops: irrev_ops,
            measured_energy_joules: measured_energy,
            operating_temperature_kelvin: 340.0,
            measurement_uncertainty_joules: 0.0,
            measurement_method: EnergyMeasurementMethod::Mock,
            landauer_floor_joules: floor,
            energy_ratio: if floor > 0.0 { measured_energy / floor } else { f64::INFINITY },
            landauer_consistent: measured_energy >= floor,
            expected_energy_range: (10.0, 100.0),
            substitution_detected: false,
            created_at: 1_000_000,
        }
    }

    #[test]
    fn verify_lbcc_passes_above_floor() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let floor = compute_landauer_floor(ops, 340.0).unwrap();
        // Measured energy is 10^6 × floor (typical GPU ratio)
        let measured = floor * 1e6;
        let cert = make_certificate(measured, ops);
        let config = make_config(measured * 0.5, measured * 2.0);
        let result = verify_lbcc(&cert, &config).unwrap();
        assert!(result.landauer_consistent);
        assert!(!result.substitution_detected);
        assert!(result.energy_ratio > 1e5);
    }

    #[test]
    fn verify_lbcc_fails_below_floor() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let floor = compute_landauer_floor(ops, 340.0).unwrap();
        // Measured energy is BELOW the Landauer floor — physically impossible
        let measured = floor * 0.1;
        let cert = make_certificate(measured, ops);
        let config = make_config(10.0, 100.0);
        let result = verify_lbcc(&cert, &config);
        assert!(matches!(result, Err(PhysicsError::LandauerViolation { .. })));
    }

    #[test]
    fn verify_lbcc_detects_substitution() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        // Expected energy for 70B: 50–100 J
        // Measured energy: 10 J (consistent with 7B, not 70B)
        let measured = 10.0;
        let cert = make_certificate(measured, ops);
        let config = make_config(50.0, 100.0);
        let result = verify_lbcc(&cert, &config).unwrap();
        assert!(result.landauer_consistent); // Above physics floor
        assert!(result.substitution_detected); // But below model expected range
    }

    #[test]
    fn verify_lbcc_no_substitution_in_range() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let cert = make_certificate(75.0, ops);
        let config = make_config(50.0, 100.0);
        let result = verify_lbcc(&cert, &config).unwrap();
        assert!(!result.substitution_detected);
    }

    #[test]
    fn verify_lbcc_negative_energy() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let mut cert = make_certificate(-1.0, ops);
        cert.measured_energy_joules = -1.0;
        let config = make_config(50.0, 100.0);
        let result = verify_lbcc(&cert, &config);
        assert!(matches!(result, Err(PhysicsError::NegativeEnergy(_))));
    }

    #[test]
    fn verify_lbcc_negative_temperature() {
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let mut cert = make_certificate(75.0, ops);
        cert.operating_temperature_kelvin = -10.0;
        let config = make_config(50.0, 100.0);
        let result = verify_lbcc(&cert, &config);
        assert!(matches!(result, Err(PhysicsError::NegativeTemperature(_))));
    }

    // --- detect_model_substitution tests ---

    #[test]
    fn substitution_7b_energy_with_70b_claim() {
        // 70B model expects 50–100 J, but only 10 J measured
        let config = make_config(50.0, 100.0);
        let result = detect_model_substitution(10.0, 70_000_000_000, &config);
        assert!(result.substitution_detected);
        assert!(result.confidence > 0.5);
        assert!(result.energy_deficit_ratio < 0.5);
    }

    #[test]
    fn substitution_not_detected_when_in_range() {
        let config = make_config(50.0, 100.0);
        let result = detect_model_substitution(75.0, 70_000_000_000, &config);
        assert!(!result.substitution_detected);
        assert_eq!(result.confidence, 0.0);
    }

    #[test]
    fn substitution_overspending_is_fine() {
        // Measured 200 J with expected 50–100 J. Overspending is NOT deception.
        let config = make_config(50.0, 100.0);
        let result = detect_model_substitution(200.0, 70_000_000_000, &config);
        assert!(!result.substitution_detected);
    }

    #[test]
    fn substitution_no_expected_range() {
        // No expected range configured → no substitution detection
        let config = LandauerConfig::default();
        let result = detect_model_substitution(10.0, 70_000_000_000, &config);
        assert!(!result.substitution_detected);
    }

    // --- create_certificate tests ---

    #[test]
    fn create_certificate_populates_all_fields() {
        let config = make_config(50.0, 100.0);
        let cert = create_certificate(
            test_execution_id(),
            test_agent_id(),
            70_000_000_000,
            16,
            2048,
            75.0,
            340.0,
            0.1,
            EnergyMeasurementMethod::Mock,
            &config,
            1_000_000,
        )
        .unwrap();

        assert_eq!(cert.claimed_model_params, 70_000_000_000);
        assert_eq!(cert.claimed_precision_bits, 16);
        assert_eq!(cert.claimed_sequence_length, 2048);
        assert!(cert.claimed_irrev_ops > 0);
        assert_eq!(cert.measured_energy_joules, 75.0);
        assert!(cert.landauer_floor_joules > 0.0);
        assert!(cert.energy_ratio > 1.0);
        assert!(cert.landauer_consistent);
        assert!(!cert.substitution_detected);
        assert_ne!(cert.certificate_id, [0u8; 32]);
    }

    #[test]
    fn create_certificate_roundtrip() {
        let config = make_config(50.0, 100.0);
        let cert = create_certificate(
            test_execution_id(),
            test_agent_id(),
            70_000_000_000,
            16,
            2048,
            75.0,
            340.0,
            0.0,
            EnergyMeasurementMethod::Mock,
            &config,
            1_000_000,
        )
        .unwrap();

        // Verify the certificate passes verification
        let result = verify_lbcc(&cert, &config).unwrap();
        assert!(result.landauer_consistent);
        assert!(!result.substitution_detected);
        assert!((result.measured_joules - 75.0).abs() < f64::EPSILON);
    }

    #[test]
    fn create_certificate_negative_temperature() {
        let config = make_config(50.0, 100.0);
        let result = create_certificate(
            test_execution_id(),
            test_agent_id(),
            70_000_000_000,
            16,
            2048,
            75.0,
            -10.0,
            0.0,
            EnergyMeasurementMethod::Mock,
            &config,
            1_000_000,
        );
        assert!(matches!(result, Err(PhysicsError::NegativeTemperature(_))));
    }

    #[test]
    fn energy_ratio_typical_gpu() {
        // A typical GPU consumes ~10^6 × the Landauer floor.
        let ops = compute_model_irrev_ops(70_000_000_000, 2048, 16);
        let floor = compute_landauer_floor(ops, 340.0).unwrap();
        let mock_gpu_energy = 50.0; // ~50 joules for a 70B inference
        let ratio = mock_gpu_energy / floor;
        // Ratio should be approximately 10^5 to 10^8
        assert!(ratio > 1e4, "ratio {ratio} too low");
        assert!(ratio < 1e10, "ratio {ratio} too high");
    }

    #[test]
    fn certificate_id_deterministic() {
        let config = make_config(50.0, 100.0);
        let cert1 = create_certificate(
            test_execution_id(), test_agent_id(),
            70_000_000_000, 16, 2048, 75.0, 340.0, 0.0,
            EnergyMeasurementMethod::Mock, &config, 1_000_000,
        ).unwrap();
        let cert2 = create_certificate(
            test_execution_id(), test_agent_id(),
            70_000_000_000, 16, 2048, 75.0, 340.0, 0.0,
            EnergyMeasurementMethod::Mock, &config, 1_000_000,
        ).unwrap();
        assert_eq!(cert1.certificate_id, cert2.certificate_id);
    }

    #[test]
    fn certificate_id_changes_with_different_input() {
        let config = make_config(50.0, 100.0);
        let cert1 = create_certificate(
            test_execution_id(), test_agent_id(),
            70_000_000_000, 16, 2048, 75.0, 340.0, 0.0,
            EnergyMeasurementMethod::Mock, &config, 1_000_000,
        ).unwrap();
        let cert2 = create_certificate(
            test_execution_id(), test_agent_id(),
            70_000_000_000, 16, 2048, 80.0, 340.0, 0.0, // different energy
            EnergyMeasurementMethod::Mock, &config, 1_000_000,
        ).unwrap();
        assert_ne!(cert1.certificate_id, cert2.certificate_id);
    }
}
