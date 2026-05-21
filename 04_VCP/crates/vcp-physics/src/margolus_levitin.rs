//! Margolus-Levitin Computation Rate Verification (MLCRV).
//!
//! The Margolus-Levitin theorem establishes an absolute physical ceiling
//! on the rate of computation: no system with energy E can perform more
//! than 4E/h orthogonal operations per second.
//!
//! Combined with the Landauer bound, this creates a two-sided constraint:
//! - Landauer: minimum energy for N operations (lower bound on energy)
//! - Margolus-Levitin: maximum ops/s for given energy (upper bound on rate)

use crate::constants::{BOLTZMANN_K, LN_2, PLANCK_H};
use crate::errors::PhysicsError;

/// Result of rate consistency verification.
#[derive(Debug, Clone)]
pub struct RateConsistencyResult {
    /// Whether the claim is consistent with both bounds.
    pub consistent: bool,
    /// Whether the Landauer energy bound is satisfied.
    pub landauer_satisfied: bool,
    /// Whether the Margolus-Levitin rate bound is satisfied.
    pub ml_satisfied: bool,
    /// Ratio of Landauer floor to measured energy (< 1.0 means satisfied).
    pub landauer_margin: f64,
    /// Ratio of claimed rate to ML ceiling (< 1.0 means satisfied).
    pub ml_margin: f64,
    /// Computed Landauer floor (joules).
    pub landauer_floor: f64,
    /// Computed ML ceiling (ops/s).
    pub ml_ceiling: f64,
    /// Claimed rate (ops/s).
    pub claimed_rate: f64,
}

/// Compute the Margolus-Levitin ceiling: maximum operations per second for given energy.
///
/// R_max = 4E / h
///
/// This is the absolute physical maximum. No computer can perform more
/// operations per second with energy E than this bound allows.
pub fn compute_ml_ceiling(energy_joules: f64) -> Result<f64, PhysicsError> {
    if energy_joules < 0.0 {
        return Err(PhysicsError::NegativeEnergy(energy_joules));
    }
    Ok(4.0 * energy_joules / PLANCK_H)
}

/// Verify that claimed computation is consistent with BOTH Landauer and ML bounds.
///
/// Three quantities must be mutually consistent:
///   - N (operations)
///   - t (time in nanoseconds)
///   - E (energy in joules)
///
/// Landauer: E >= N × k_B × T × ln(2)
/// ML:       N/t <= 4E/h
///
/// If either bound is violated, the claim is physically impossible.
pub fn verify_rate_consistency(
    claimed_ops: u128,
    duration_ns: u64,
    energy_joules: f64,
    temperature_kelvin: f64,
) -> Result<RateConsistencyResult, PhysicsError> {
    if energy_joules < 0.0 {
        return Err(PhysicsError::NegativeEnergy(energy_joules));
    }
    if temperature_kelvin < 0.0 {
        return Err(PhysicsError::NegativeTemperature(temperature_kelvin));
    }
    if duration_ns == 0 {
        return Err(PhysicsError::ZeroDuration);
    }

    let duration_s = duration_ns as f64 / 1e9;
    let claimed_rate = claimed_ops as f64 / duration_s;

    // Landauer bound: minimum energy for N irreversible operations
    let landauer_floor = claimed_ops as f64 * BOLTZMANN_K * temperature_kelvin * LN_2;
    let landauer_satisfied = energy_joules >= landauer_floor;
    let landauer_margin = if energy_joules > 0.0 {
        landauer_floor / energy_joules
    } else if landauer_floor == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    // Margolus-Levitin bound: maximum rate for given energy
    let ml_ceiling = compute_ml_ceiling(energy_joules)?;
    let ml_satisfied = claimed_rate <= ml_ceiling;
    let ml_margin = if ml_ceiling > 0.0 {
        claimed_rate / ml_ceiling
    } else if claimed_rate == 0.0 {
        0.0
    } else {
        f64::INFINITY
    };

    let consistent = landauer_satisfied && ml_satisfied;

    Ok(RateConsistencyResult {
        consistent,
        landauer_satisfied,
        ml_satisfied,
        landauer_margin,
        ml_margin,
        landauer_floor,
        ml_ceiling,
        claimed_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ml_ceiling_one_joule() {
        let ceiling = compute_ml_ceiling(1.0).unwrap();
        // 4 / h ≈ 6.038 × 10^33
        assert!(ceiling > 6.0e33);
        assert!(ceiling < 6.1e33);
    }

    #[test]
    fn ml_ceiling_zero_joules() {
        let ceiling = compute_ml_ceiling(0.0).unwrap();
        assert_eq!(ceiling, 0.0);
    }

    #[test]
    fn ml_ceiling_negative_energy() {
        let result = compute_ml_ceiling(-1.0);
        assert!(matches!(result, Err(PhysicsError::NegativeEnergy(_))));
    }

    #[test]
    fn ml_ceiling_monotonic() {
        let c1 = compute_ml_ceiling(1.0).unwrap();
        let c10 = compute_ml_ceiling(10.0).unwrap();
        let c100 = compute_ml_ceiling(100.0).unwrap();
        assert!(c1 < c10);
        assert!(c10 < c100);
    }

    #[test]
    fn ml_ceiling_linear() {
        // Ceiling should scale linearly with energy
        let c1 = compute_ml_ceiling(1.0).unwrap();
        let c2 = compute_ml_ceiling(2.0).unwrap();
        assert!((c2 - 2.0 * c1).abs() / c1 < 1e-10);
    }

    #[test]
    fn rate_consistency_valid_gpu() {
        // Realistic GPU parameters:
        // 70B model, FP16: ~4.6e15 irreversible ops
        // Duration: 10 seconds
        // Energy: 3000 J (300W × 10s)
        // Temperature: 340K
        let ops: u128 = 4_608_000_000_000_000;
        let result = verify_rate_consistency(ops, 10_000_000_000, 3000.0, 340.0).unwrap();
        assert!(result.consistent);
        assert!(result.landauer_satisfied);
        assert!(result.ml_satisfied);
        assert!(result.landauer_margin < 1.0);
        assert!(result.ml_margin < 1.0);
    }

    #[test]
    fn rate_consistency_exceeds_ml_ceiling() {
        // Claim: 10^38 ops in 1 nanosecond with 1 joule
        // ML ceiling for 1J ≈ 6e33 ops/s, so 10^38 ops/ns = 10^47 ops/s → violates
        let result = verify_rate_consistency(
            10u128.pow(38),
            1,  // 1 nanosecond
            1.0,
            300.0,
        ).unwrap();
        assert!(!result.ml_satisfied);
        assert!(!result.consistent);
    }

    #[test]
    fn rate_consistency_energy_below_landauer() {
        // Claim many ops but very little energy
        let ops: u128 = 10u128.pow(20);
        // Landauer floor at 300K: 10^20 × 1.38e-23 × 300 × 0.693 ≈ 2.87e-1 J
        // But we claim only 1e-10 J
        let result = verify_rate_consistency(ops, 1_000_000_000, 1e-10, 300.0).unwrap();
        assert!(!result.landauer_satisfied);
        assert!(!result.consistent);
    }

    #[test]
    fn rate_consistency_both_satisfied() {
        // Conservative claim: few ops, long time, lots of energy
        let result = verify_rate_consistency(1000, 1_000_000_000, 100.0, 300.0).unwrap();
        assert!(result.consistent);
        assert!(result.landauer_satisfied);
        assert!(result.ml_satisfied);
    }

    #[test]
    fn rate_consistency_zero_duration() {
        let result = verify_rate_consistency(1000, 0, 100.0, 300.0);
        assert!(matches!(result, Err(PhysicsError::ZeroDuration)));
    }

    #[test]
    fn rate_consistency_negative_energy() {
        let result = verify_rate_consistency(1000, 1_000_000_000, -1.0, 300.0);
        assert!(matches!(result, Err(PhysicsError::NegativeEnergy(_))));
    }

    #[test]
    fn rate_consistency_negative_temperature() {
        let result = verify_rate_consistency(1000, 1_000_000_000, 100.0, -10.0);
        assert!(matches!(result, Err(PhysicsError::NegativeTemperature(_))));
    }

    #[test]
    fn rate_consistency_zero_ops() {
        let result = verify_rate_consistency(0, 1_000_000_000, 100.0, 300.0).unwrap();
        assert!(result.consistent);
        assert_eq!(result.claimed_rate, 0.0);
    }

    #[test]
    fn lower_temperature_lower_landauer_same_ml() {
        // Lower temperature → lower Landauer floor, but ML ceiling is temperature-independent
        let r200 = verify_rate_consistency(10u128.pow(15), 1_000_000_000, 100.0, 200.0).unwrap();
        let r400 = verify_rate_consistency(10u128.pow(15), 1_000_000_000, 100.0, 400.0).unwrap();
        assert!(r200.landauer_floor < r400.landauer_floor);
        assert!((r200.ml_ceiling - r400.ml_ceiling).abs() < 1e-10);
    }

    #[test]
    fn more_energy_higher_ceiling() {
        let r1 = verify_rate_consistency(10u128.pow(15), 1_000_000_000, 10.0, 300.0).unwrap();
        let r2 = verify_rate_consistency(10u128.pow(15), 1_000_000_000, 100.0, 300.0).unwrap();
        assert!(r1.ml_ceiling < r2.ml_ceiling);
    }
}
