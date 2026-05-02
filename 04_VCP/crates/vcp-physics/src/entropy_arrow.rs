//! Entropic Arrow of Computation (EAC).
//!
//! Verifies that entropy is monotonically non-decreasing across computation
//! checkpoints. This is a direct consequence of the Second Law of
//! Thermodynamics: total entropy of an isolated system never decreases.
//!
//! If a claimed computation trace shows decreasing entropy, the trace
//! is either fabricated or the system is not properly isolated (indicating
//! hidden inputs that were not declared).

use crate::errors::PhysicsError;

/// Result of entropy monotonicity verification.
#[derive(Debug, Clone)]
pub struct EntropyMonotonicityResult {
    /// Whether entropy is monotonically non-decreasing.
    pub is_monotonic: bool,
    /// List of violations: (index, expected_min, actual_value).
    /// Index is the position where entropy decreased relative to the previous value.
    pub violations: Vec<(usize, f64, f64)>,
    /// Total entropy produced (last - first), or 0.0 if < 2 values.
    pub total_entropy_produced: f64,
    /// Maximum entropy production rate (entropy/ns), or 0.0 if not computed.
    pub max_production_rate: f64,
}

/// Verify that entropy is monotonically non-decreasing across checkpoints.
///
/// This is a consequence of the Second Law of Thermodynamics applied
/// to computation. Any decrease in Shannon entropy between successive
/// checkpoints indicates either fabrication or undeclared inputs.
///
/// # Errors
///
/// Returns `Err(InsufficientSamples)` if fewer than 1 value is provided.
pub fn verify_entropy_monotonicity(
    entropy_values: &[f64],
) -> Result<EntropyMonotonicityResult, PhysicsError> {
    if entropy_values.is_empty() {
        return Err(PhysicsError::InsufficientSamples { needed: 1, got: 0 });
    }

    if entropy_values.len() == 1 {
        return Ok(EntropyMonotonicityResult {
            is_monotonic: true,
            violations: Vec::new(),
            total_entropy_produced: 0.0,
            max_production_rate: 0.0,
        });
    }

    let mut violations = Vec::new();
    for i in 1..entropy_values.len() {
        if entropy_values[i] < entropy_values[i - 1] {
            violations.push((i, entropy_values[i - 1], entropy_values[i]));
        }
    }

    let total_entropy_produced = entropy_values[entropy_values.len() - 1] - entropy_values[0];
    let is_monotonic = violations.is_empty();

    Ok(EntropyMonotonicityResult {
        is_monotonic,
        violations,
        total_entropy_produced,
        max_production_rate: 0.0, // Computed separately with timestamps
    })
}

/// Compute entropy production rate between consecutive checkpoints.
///
/// Returns a vector of rates (entropy per nanosecond) for each
/// consecutive pair of checkpoints.
///
/// # Errors
///
/// Returns `Err(InsufficientSamples)` if fewer than 2 values.
/// Returns `Err(LengthMismatch)` if arrays differ in length.
pub fn compute_entropy_production_rates(
    entropy_values: &[f64],
    timestamps_ns: &[u64],
) -> Result<Vec<f64>, PhysicsError> {
    if entropy_values.len() != timestamps_ns.len() {
        return Err(PhysicsError::LengthMismatch {
            a: entropy_values.len(),
            b: timestamps_ns.len(),
        });
    }
    if entropy_values.len() < 2 {
        return Err(PhysicsError::InsufficientSamples {
            needed: 2,
            got: entropy_values.len(),
        });
    }

    let mut rates = Vec::with_capacity(entropy_values.len() - 1);
    for i in 1..entropy_values.len() {
        let dt_ns = timestamps_ns[i].saturating_sub(timestamps_ns[i - 1]);
        if dt_ns == 0 {
            // Zero time interval: rate is infinite if entropy changed, else 0.
            if (entropy_values[i] - entropy_values[i - 1]).abs() > f64::EPSILON {
                rates.push(f64::INFINITY);
            } else {
                rates.push(0.0);
            }
        } else {
            let d_entropy = entropy_values[i] - entropy_values[i - 1];
            rates.push(d_entropy / dt_ns as f64);
        }
    }

    Ok(rates)
}

/// Verify entropy monotonicity with timestamps to compute production rates.
///
/// Combines `verify_entropy_monotonicity` with `compute_entropy_production_rates`
/// and fills in the `max_production_rate` field.
///
/// # Errors
///
/// Propagates errors from the sub-functions.
pub fn verify_entropy_with_rates(
    entropy_values: &[f64],
    timestamps_ns: &[u64],
) -> Result<EntropyMonotonicityResult, PhysicsError> {
    if entropy_values.len() != timestamps_ns.len() {
        return Err(PhysicsError::LengthMismatch {
            a: entropy_values.len(),
            b: timestamps_ns.len(),
        });
    }

    let mut result = verify_entropy_monotonicity(entropy_values)?;

    if entropy_values.len() >= 2 {
        let rates = compute_entropy_production_rates(entropy_values, timestamps_ns)?;
        result.max_production_rate = rates
            .iter()
            .copied()
            .filter(|r| r.is_finite())
            .fold(0.0_f64, f64::max);
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strictly_increasing_passes() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = verify_entropy_monotonicity(&values).unwrap();
        assert!(result.is_monotonic);
        assert!(result.violations.is_empty());
        assert!((result.total_entropy_produced - 4.0).abs() < f64::EPSILON);
    }

    #[test]
    fn constant_passes() {
        // Non-decreasing allows equality
        let values = vec![3.0, 3.0, 3.0, 3.0];
        let result = verify_entropy_monotonicity(&values).unwrap();
        assert!(result.is_monotonic);
        assert!(result.violations.is_empty());
        assert!((result.total_entropy_produced).abs() < f64::EPSILON);
    }

    #[test]
    fn one_decrease_fails() {
        let values = vec![1.0, 2.0, 1.5, 3.0];
        let result = verify_entropy_monotonicity(&values).unwrap();
        assert!(!result.is_monotonic);
        assert_eq!(result.violations.len(), 1);
        assert_eq!(result.violations[0].0, 2); // index 2
        assert!((result.violations[0].1 - 2.0).abs() < f64::EPSILON); // expected >= 2.0
        assert!((result.violations[0].2 - 1.5).abs() < f64::EPSILON); // actual 1.5
    }

    #[test]
    fn multiple_decreases_reports_all() {
        let values = vec![5.0, 3.0, 4.0, 2.0, 6.0];
        let result = verify_entropy_monotonicity(&values).unwrap();
        assert!(!result.is_monotonic);
        assert_eq!(result.violations.len(), 2);
        // Violation at index 1: 3.0 < 5.0
        assert_eq!(result.violations[0].0, 1);
        // Violation at index 3: 2.0 < 4.0
        assert_eq!(result.violations[1].0, 3);
    }

    #[test]
    fn empty_returns_error() {
        let result = verify_entropy_monotonicity(&[]);
        assert!(matches!(
            result,
            Err(PhysicsError::InsufficientSamples { needed: 1, got: 0 })
        ));
    }

    #[test]
    fn single_value_passes() {
        let result = verify_entropy_monotonicity(&[42.0]).unwrap();
        assert!(result.is_monotonic);
        assert!(result.violations.is_empty());
        assert_eq!(result.total_entropy_produced, 0.0);
    }

    #[test]
    fn two_values_increasing() {
        let result = verify_entropy_monotonicity(&[1.0, 2.0]).unwrap();
        assert!(result.is_monotonic);
        assert!((result.total_entropy_produced - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn two_values_decreasing() {
        let result = verify_entropy_monotonicity(&[2.0, 1.0]).unwrap();
        assert!(!result.is_monotonic);
        assert_eq!(result.violations.len(), 1);
    }

    // --- Production rate tests ---

    #[test]
    fn constant_entropy_constant_rate() {
        // Entropy increases by 1.0 per 1_000_000 ns → rate = 1e-6
        let values = vec![0.0, 1.0, 2.0, 3.0];
        let timestamps = vec![0, 1_000_000, 2_000_000, 3_000_000];
        let rates = compute_entropy_production_rates(&values, &timestamps).unwrap();
        assert_eq!(rates.len(), 3);
        for rate in &rates {
            assert!((*rate - 1e-6).abs() < 1e-15);
        }
    }

    #[test]
    fn production_rates_mismatched_lengths() {
        let values = vec![1.0, 2.0, 3.0];
        let timestamps = vec![0, 1_000_000];
        let result = compute_entropy_production_rates(&values, &timestamps);
        assert!(matches!(result, Err(PhysicsError::LengthMismatch { .. })));
    }

    #[test]
    fn production_rates_too_few_values() {
        let result = compute_entropy_production_rates(&[1.0], &[0]);
        assert!(matches!(
            result,
            Err(PhysicsError::InsufficientSamples { needed: 2, .. })
        ));
    }

    #[test]
    fn production_rates_variable() {
        let values = vec![0.0, 1.0, 5.0];
        let timestamps = vec![0, 1_000_000_000, 2_000_000_000]; // 1 second intervals
        let rates = compute_entropy_production_rates(&values, &timestamps).unwrap();
        assert_eq!(rates.len(), 2);
        assert!((rates[0] - 1e-9).abs() < 1e-18); // 1.0 / 1e9
        assert!((rates[1] - 4e-9).abs() < 1e-18); // 4.0 / 1e9
    }

    // --- Combined verification ---

    #[test]
    fn verify_with_rates_monotonic() {
        let values = vec![1.0, 2.0, 4.0];
        let timestamps = vec![0, 1_000_000, 2_000_000];
        let result = verify_entropy_with_rates(&values, &timestamps).unwrap();
        assert!(result.is_monotonic);
        assert!(result.max_production_rate > 0.0);
    }

    #[test]
    fn verify_with_rates_length_mismatch() {
        let result = verify_entropy_with_rates(&[1.0, 2.0], &[0]);
        assert!(matches!(result, Err(PhysicsError::LengthMismatch { .. })));
    }

    #[test]
    fn verify_with_rates_computes_max_rate() {
        let values = vec![0.0, 1.0, 10.0]; // Big jump at index 2
        let timestamps = vec![0, 1_000_000_000, 2_000_000_000];
        let result = verify_entropy_with_rates(&values, &timestamps).unwrap();
        // Max rate should be 9.0 / 1e9 = 9e-9
        assert!((result.max_production_rate - 9e-9).abs() < 1e-18);
    }

    #[test]
    fn zero_time_interval_entropy_changed() {
        let values = vec![0.0, 1.0];
        let timestamps = vec![100, 100]; // Same timestamp
        let rates = compute_entropy_production_rates(&values, &timestamps).unwrap();
        assert_eq!(rates.len(), 1);
        assert!(rates[0].is_infinite());
    }

    #[test]
    fn zero_time_interval_entropy_unchanged() {
        let values = vec![1.0, 1.0];
        let timestamps = vec![100, 100];
        let rates = compute_entropy_production_rates(&values, &timestamps).unwrap();
        assert_eq!(rates.len(), 1);
        assert_eq!(rates[0], 0.0);
    }
}
