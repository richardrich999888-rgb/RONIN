//! Thermodynamic Execution Signatures (TES).
//!
//! Captures the power profile of a computation as a verifiable signature.
//! Different computations (model sizes, architectures) produce distinct
//! power draw patterns. These can be used to verify that the claimed
//! computation actually occurred.

use crate::errors::PhysicsError;
use sha2::{Digest, Sha256};
use vcp_types::identifiers::ExecutionId;

/// A single power measurement sample.
#[derive(Debug, Clone, Copy)]
pub struct PowerSample {
    /// Timestamp in nanoseconds since measurement start.
    pub timestamp_ns: u64,
    /// Instantaneous power draw in watts.
    pub watts: f64,
}

/// Thermodynamic Execution Signature — power profile of a computation.
#[derive(Debug, Clone)]
pub struct ThermodynamicSignature {
    /// Unique signature identifier.
    pub signature_id: [u8; 32],
    /// The execution this signature covers.
    pub execution_id: ExecutionId,
    /// Raw power samples.
    pub power_samples: Vec<PowerSample>,
    /// Sampling rate in Hz.
    pub sample_rate_hz: u32,
    /// Total energy consumed (joules), computed by trapezoidal integration.
    pub total_energy_joules: f64,
    /// Peak power observed (watts).
    pub peak_power_watts: f64,
    /// Mean power (watts).
    pub mean_power_watts: f64,
    /// Power variance (watts^2).
    pub power_variance: f64,
    /// Total duration (nanoseconds).
    pub duration_ns: u64,
}

/// Compute total energy from power samples using trapezoidal integration.
///
/// Integrates P(t) dt using the trapezoidal rule:
/// E = Σ (t_{i+1} - t_i) × (P_i + P_{i+1}) / 2
///
/// # Errors
///
/// Returns `Err(InsufficientSamples)` if fewer than 2 samples.
pub fn compute_energy_from_samples(samples: &[PowerSample]) -> Result<f64, PhysicsError> {
    if samples.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: samples.len(),
        });
    }

    let mut total_energy = 0.0;
    for i in 0..samples.len() - 1 {
        let dt_s = (samples[i + 1].timestamp_ns - samples[i].timestamp_ns) as f64 / 1e9;
        let avg_power = (samples[i].watts + samples[i + 1].watts) / 2.0;
        total_energy += dt_s * avg_power;
    }

    Ok(total_energy)
}

/// Compute peak power from samples.
pub fn compute_peak_power(samples: &[PowerSample]) -> Result<f64, PhysicsError> {
    if samples.is_empty() {
        return Err(PhysicsError::InsufficientSamples {
            needed: 1,
            got: 0,
        });
    }
    Ok(samples
        .iter()
        .map(|s| s.watts)
        .fold(f64::NEG_INFINITY, f64::max))
}

/// Compute mean power from samples.
pub fn compute_mean_power(samples: &[PowerSample]) -> Result<f64, PhysicsError> {
    if samples.is_empty() {
        return Err(PhysicsError::InsufficientSamples {
            needed: 1,
            got: 0,
        });
    }
    let sum: f64 = samples.iter().map(|s| s.watts).sum();
    Ok(sum / samples.len() as f64)
}

/// Compute power variance from samples.
pub fn compute_power_variance(samples: &[PowerSample]) -> Result<f64, PhysicsError> {
    if samples.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: samples.len(),
        });
    }
    let mean = compute_mean_power(samples)?;
    let sum_sq: f64 = samples.iter().map(|s| (s.watts - mean).powi(2)).sum();
    Ok(sum_sq / (samples.len() - 1) as f64) // Bessel's correction
}

/// Compare two thermodynamic signatures for similarity.
///
/// Uses Pearson correlation on the power profiles. Returns a coefficient
/// in [0, 1], where 1.0 means identical profiles and 0.0 means
/// completely uncorrelated.
///
/// # Errors
///
/// Returns `Err(InsufficientSamples)` if either signature has < 2 samples.
pub fn compare_signatures(
    expected: &ThermodynamicSignature,
    actual: &ThermodynamicSignature,
) -> Result<f64, PhysicsError> {
    if expected.power_samples.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: expected.power_samples.len(),
        });
    }
    if actual.power_samples.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: actual.power_samples.len(),
        });
    }

    // Resample both signatures to the same number of points for comparison.
    // Use the minimum length.
    let n = std::cmp::min(expected.power_samples.len(), actual.power_samples.len());
    let exp_values: Vec<f64> = resample_power(&expected.power_samples, n);
    let act_values: Vec<f64> = resample_power(&actual.power_samples, n);

    // Pearson correlation
    let mean_exp: f64 = exp_values.iter().sum::<f64>() / n as f64;
    let mean_act: f64 = act_values.iter().sum::<f64>() / n as f64;

    let mut cov = 0.0;
    let mut var_exp = 0.0;
    let mut var_act = 0.0;

    for i in 0..n {
        let de = exp_values[i] - mean_exp;
        let da = act_values[i] - mean_act;
        cov += de * da;
        var_exp += de * de;
        var_act += da * da;
    }

    if var_exp < f64::EPSILON || var_act < f64::EPSILON {
        // One or both signals are constant — return 1.0 if both constant
        // at same level, 0.0 otherwise.
        if var_exp < f64::EPSILON && var_act < f64::EPSILON {
            return Ok(if (mean_exp - mean_act).abs() < f64::EPSILON {
                1.0
            } else {
                0.0
            });
        }
        return Ok(0.0);
    }

    let pearson = cov / (var_exp.sqrt() * var_act.sqrt());
    // Clamp to [0, 1] (negative correlation treated as 0 for similarity)
    Ok(pearson.clamp(0.0, 1.0))
}

/// Resample a power signal to exactly `n` points using linear interpolation.
fn resample_power(samples: &[PowerSample], n: usize) -> Vec<f64> {
    if samples.len() == n {
        return samples.iter().map(|s| s.watts).collect();
    }

    let total_duration = samples.last().unwrap().timestamp_ns - samples.first().unwrap().timestamp_ns;
    let mut result = Vec::with_capacity(n);

    for i in 0..n {
        let t = samples.first().unwrap().timestamp_ns as f64
            + (i as f64 / (n - 1).max(1) as f64) * total_duration as f64;

        // Find the surrounding samples
        let mut idx = 0;
        while idx + 1 < samples.len() && (samples[idx + 1].timestamp_ns as f64) < t {
            idx += 1;
        }

        if idx + 1 >= samples.len() {
            result.push(samples.last().unwrap().watts);
        } else {
            let t0 = samples[idx].timestamp_ns as f64;
            let t1 = samples[idx + 1].timestamp_ns as f64;
            let dt = t1 - t0;
            if dt < f64::EPSILON {
                result.push(samples[idx].watts);
            } else {
                let frac = (t - t0) / dt;
                let interpolated =
                    samples[idx].watts * (1.0 - frac) + samples[idx + 1].watts * frac;
                result.push(interpolated);
            }
        }
    }

    result
}

/// Build a ThermodynamicSignature from raw power samples.
pub fn build_signature(
    execution_id: ExecutionId,
    samples: Vec<PowerSample>,
    sample_rate_hz: u32,
) -> Result<ThermodynamicSignature, PhysicsError> {
    if samples.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: samples.len(),
        });
    }

    let total_energy = compute_energy_from_samples(&samples)?;
    let peak_power = compute_peak_power(&samples)?;
    let mean_power = compute_mean_power(&samples)?;
    let variance = compute_power_variance(&samples)?;
    let duration_ns = samples.last().unwrap().timestamp_ns - samples.first().unwrap().timestamp_ns;

    // Content-addressed signature ID using domain-prefixed SHA-256
    let mut hasher = Sha256::new();
    hasher.update(b"VCP-TES/");
    hasher.update(execution_id.as_bytes());
    hasher.update(total_energy.to_le_bytes());
    hasher.update(peak_power.to_le_bytes());
    hasher.update(duration_ns.to_le_bytes());
    let mut signature_id = [0u8; 32];
    signature_id.copy_from_slice(&hasher.finalize());

    Ok(ThermodynamicSignature {
        signature_id,
        execution_id,
        power_samples: samples,
        sample_rate_hz,
        total_energy_joules: total_energy,
        peak_power_watts: peak_power,
        mean_power_watts: mean_power,
        power_variance: variance,
        duration_ns,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_execution_id() -> ExecutionId {
        ExecutionId::new([3u8; 32]).expect("non-zero test execution ID")
    }

    fn constant_power_samples(watts: f64, duration_s: f64, n: usize) -> Vec<PowerSample> {
        let dt_ns = (duration_s * 1e9) as u64 / (n - 1) as u64;
        (0..n)
            .map(|i| PowerSample {
                timestamp_ns: i as u64 * dt_ns,
                watts,
            })
            .collect()
    }

    fn linear_ramp_samples(
        start_watts: f64,
        end_watts: f64,
        duration_s: f64,
        n: usize,
    ) -> Vec<PowerSample> {
        let dt_ns = (duration_s * 1e9) as u64 / (n - 1) as u64;
        (0..n)
            .map(|i| {
                let frac = i as f64 / (n - 1) as f64;
                PowerSample {
                    timestamp_ns: i as u64 * dt_ns,
                    watts: start_watts + (end_watts - start_watts) * frac,
                }
            })
            .collect()
    }

    #[test]
    fn constant_power_energy() {
        // 100W for 1s = 100J
        let samples = constant_power_samples(100.0, 1.0, 100);
        let energy = compute_energy_from_samples(&samples).unwrap();
        assert!(
            (energy - 100.0).abs() < 0.1,
            "expected ~100J, got {energy}"
        );
    }

    #[test]
    fn linear_ramp_energy() {
        // Linear ramp 0W → 200W over 1s
        // Trapezoidal integral = 0.5 × (0 + 200) × 1 = 100J
        let samples = linear_ramp_samples(0.0, 200.0, 1.0, 1000);
        let energy = compute_energy_from_samples(&samples).unwrap();
        assert!(
            (energy - 100.0).abs() < 0.5,
            "expected ~100J, got {energy}"
        );
    }

    #[test]
    fn empty_samples_error() {
        let result = compute_energy_from_samples(&[]);
        assert!(matches!(
            result,
            Err(PhysicsError::InsufficientSamples { needed: 2, got: 0 })
        ));
    }

    #[test]
    fn single_sample_error() {
        let result = compute_energy_from_samples(&[PowerSample {
            timestamp_ns: 0,
            watts: 100.0,
        }]);
        assert!(matches!(
            result,
            Err(PhysicsError::InsufficientSamples { needed: 2, got: 1 })
        ));
    }

    #[test]
    fn peak_power_detected() {
        let samples = vec![
            PowerSample { timestamp_ns: 0, watts: 100.0 },
            PowerSample { timestamp_ns: 1_000_000, watts: 300.0 },
            PowerSample { timestamp_ns: 2_000_000, watts: 150.0 },
            PowerSample { timestamp_ns: 3_000_000, watts: 250.0 },
        ];
        let peak = compute_peak_power(&samples).unwrap();
        assert!((peak - 300.0).abs() < f64::EPSILON);
    }

    #[test]
    fn mean_power_computed() {
        let samples = vec![
            PowerSample { timestamp_ns: 0, watts: 100.0 },
            PowerSample { timestamp_ns: 1_000_000, watts: 200.0 },
            PowerSample { timestamp_ns: 2_000_000, watts: 300.0 },
        ];
        let mean = compute_mean_power(&samples).unwrap();
        assert!((mean - 200.0).abs() < f64::EPSILON);
    }

    #[test]
    fn variance_computed() {
        // Values: 100, 200, 300. Mean = 200.
        // Variance (Bessel): [(100-200)^2 + (200-200)^2 + (300-200)^2] / 2 = 10000
        let samples = vec![
            PowerSample { timestamp_ns: 0, watts: 100.0 },
            PowerSample { timestamp_ns: 1_000_000, watts: 200.0 },
            PowerSample { timestamp_ns: 2_000_000, watts: 300.0 },
        ];
        let var = compute_power_variance(&samples).unwrap();
        assert!((var - 10000.0).abs() < f64::EPSILON);
    }

    #[test]
    fn identical_signatures_correlation_one() {
        let samples = constant_power_samples(100.0, 1.0, 50);
        // Add some variation
        let varied: Vec<PowerSample> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| PowerSample {
                timestamp_ns: s.timestamp_ns,
                watts: s.watts + (i as f64).sin() * 10.0,
            })
            .collect();

        let sig1 = build_signature(test_execution_id(), varied.clone(), 50).unwrap();
        let sig2 = build_signature(test_execution_id(), varied.clone(), 50).unwrap();

        let correlation = compare_signatures(&sig1, &sig2).unwrap();
        assert!(
            (correlation - 1.0).abs() < 1e-10,
            "identical signatures should have correlation 1.0, got {correlation}"
        );
    }

    #[test]
    fn different_signatures_low_correlation() {
        // One signature: constant 100W
        let samples1 = constant_power_samples(100.0, 1.0, 50);
        // Other signature: sinusoidal power
        let samples2: Vec<PowerSample> = (0..50)
            .map(|i| PowerSample {
                timestamp_ns: i as u64 * 20_000_000,
                watts: 100.0 + 50.0 * (i as f64 * 0.5).sin(),
            })
            .collect();

        let sig1 = build_signature(test_execution_id(), samples1, 50).unwrap();
        let sig2 = build_signature(test_execution_id(), samples2, 50).unwrap();

        let correlation = compare_signatures(&sig1, &sig2).unwrap();
        // Constant vs sinusoidal → low correlation
        assert!(
            correlation < 0.5,
            "different signatures should have low correlation, got {correlation}"
        );
    }

    #[test]
    fn build_signature_populates_fields() {
        let samples = linear_ramp_samples(50.0, 150.0, 2.0, 100);
        let sig = build_signature(test_execution_id(), samples, 50).unwrap();
        assert!(sig.total_energy_joules > 0.0);
        assert!((sig.peak_power_watts - 150.0).abs() < 1.0);
        assert!((sig.mean_power_watts - 100.0).abs() < 1.0);
        assert!(sig.power_variance > 0.0);
        assert!(sig.duration_ns > 0);
        assert_ne!(sig.signature_id, [0u8; 32]);
    }

    #[test]
    fn build_signature_insufficient_samples() {
        let result = build_signature(
            test_execution_id(),
            vec![PowerSample { timestamp_ns: 0, watts: 100.0 }],
            1,
        );
        assert!(matches!(
            result,
            Err(PhysicsError::InsufficientSamples { .. })
        ));
    }

    #[test]
    fn signature_id_deterministic() {
        let samples = constant_power_samples(100.0, 1.0, 10);
        let sig1 = build_signature(test_execution_id(), samples.clone(), 10).unwrap();
        let sig2 = build_signature(test_execution_id(), samples, 10).unwrap();
        assert_eq!(sig1.signature_id, sig2.signature_id);
    }
}
