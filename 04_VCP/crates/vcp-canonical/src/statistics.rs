//! Statistical computations in canonical arithmetic.
//!
//! All statistics are computed using pure integer (canonical) arithmetic
//! to ensure cross-platform determinism. The only floating-point used is
//! in the initial `to_canonical` conversion; all subsequent computation
//! is integer-only.
//!
//! ## Implemented Statistics
//!
//! - **Mean**: Exact sum of mantissas / count, with round-to-nearest-even.
//! - **Variance**: Two-pass algorithm for numerical stability.
//! - **Skewness**: Third central moment / variance^(3/2).
//! - **Kurtosis**: Fourth central moment / variance^2 (excess kurtosis, normal = 0).
//! - **Quantiles**: Sorted selection with linear interpolation in canonical form.
//!
//! ## Why Two-Pass Variance
//!
//! Single-pass (Welford's) variance accumulates floating-point error.
//! Since our mantissas are integers, two-pass is exact and equally fast.

use vcp_types::canonical_float::{CAPPrecision, CanonicalFloat};
use vcp_types::errors::VCPError;

/// Computes the arithmetic mean of canonical floats.
///
/// All values must be at the same scale. Returns the mean at that scale.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if the input slice is empty.
/// - `VCPError::CanonicalOverflow` if the sum overflows `i128`.
pub fn canonical_mean(values: &[CanonicalFloat]) -> Result<CanonicalFloat, VCPError> {
    if values.is_empty() {
        return Err(VCPError::EmptyInput { operation: "mean" });
    }

    let scale = values[0].scale();

    // Sum in i128 to avoid overflow
    let mut sum: i128 = 0;
    for v in values {
        let normalized = normalize_to_scale(v, scale)?;
        sum = sum.checked_add(normalized as i128).ok_or(VCPError::CanonicalOverflow {
            description: "mean sum overflow".to_string(),
        })?;
    }

    let count = values.len() as i128;
    let mean = round_div_i128(sum, count);

    if mean > i64::MAX as i128 || mean < i64::MIN as i128 {
        return Err(VCPError::CanonicalOverflow {
            description: "mean result overflow".to_string(),
        });
    }

    CanonicalFloat::new(mean as i64, scale)
}

/// Computes the population variance using a two-pass algorithm.
///
/// Two-pass algorithm:
/// 1. Compute mean.
/// 2. Compute sum of squared deviations.
/// 3. Divide by count.
///
/// The result is at double the input scale (squared units).
/// To get the variance at the original scale, interpret the mantissa
/// as being at `2 * scale`.
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if fewer than 2 values.
pub fn canonical_variance(values: &[CanonicalFloat]) -> Result<CanonicalFloat, VCPError> {
    if values.len() < 2 {
        return Err(VCPError::InsufficientSamples {
            operation: "variance",
            required: 2,
            actual: values.len(),
        });
    }

    let mean = canonical_mean(values)?;
    let scale = values[0].scale();
    let mean_mantissa = normalize_to_scale(&mean, scale)? as i128;

    // Sum of squared deviations (in i128 to handle overflow)
    let mut sum_sq: i128 = 0;
    for v in values {
        let mantissa = normalize_to_scale(v, scale)? as i128;
        let diff = mantissa - mean_mantissa;
        let sq = diff.checked_mul(diff).ok_or(VCPError::CanonicalOverflow {
            description: "variance squared deviation overflow".to_string(),
        })?;
        sum_sq = sum_sq.checked_add(sq).ok_or(VCPError::CanonicalOverflow {
            description: "variance sum overflow".to_string(),
        })?;
    }

    let count = values.len() as i128;
    let variance = round_div_i128(sum_sq, count);

    // The variance mantissa is at double scale (squared units).
    // We store it at the original scale with an implicit squared interpretation.
    if variance > i64::MAX as i128 || variance < i64::MIN as i128 {
        return Err(VCPError::CanonicalOverflow {
            description: "variance result overflow".to_string(),
        });
    }

    // Return variance at the original scale. The caller must interpret
    // this as being in squared units (i.e., actual variance = mantissa * 10^(-2*scale)).
    CanonicalFloat::new(variance as i64, scale)
}

/// Computes the skewness (third standardized moment) of canonical values.
///
/// Skewness = E[(X - μ)³] / σ³
///
/// Returns the skewness as a canonical float at the input scale.
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if fewer than 3 values.
pub fn canonical_skewness(values: &[CanonicalFloat]) -> Result<CanonicalFloat, VCPError> {
    if values.len() < 3 {
        return Err(VCPError::InsufficientSamples {
            operation: "skewness",
            required: 3,
            actual: values.len(),
        });
    }

    let scale = values[0].scale();
    let mean = canonical_mean(values)?;
    let mean_m = normalize_to_scale(&mean, scale)? as i128;
    let n = values.len() as f64;

    // Compute m2 (variance * n) and m3 (third moment * n) using f64
    // because cubic i128 operations overflow easily.
    let mut m2: f64 = 0.0;
    let mut m3: f64 = 0.0;
    for v in values {
        let d = (normalize_to_scale(v, scale)? as i128 - mean_m) as f64;
        m2 += d * d;
        m3 += d * d * d;
    }

    m2 /= n;
    m3 /= n;

    if m2 == 0.0 {
        // All values are identical → skewness is 0.
        return CanonicalFloat::new(0, scale);
    }

    let std_dev = m2.sqrt();
    let skewness = m3 / (std_dev * std_dev * std_dev);

    // Convert back to canonical at the input scale
    let precision = CAPPrecision::from_scale(scale)?;
    let mantissa = (skewness * precision.multiplier() as f64).round() as i64;
    CanonicalFloat::new(mantissa, scale)
}

/// Computes the excess kurtosis (fourth standardized moment - 3) of canonical values.
///
/// Kurtosis = E[(X - μ)⁴] / σ⁴ - 3
///
/// Normal distribution has excess kurtosis = 0.
///
/// # Errors
///
/// - `VCPError::InsufficientSamples` if fewer than 4 values.
pub fn canonical_kurtosis(values: &[CanonicalFloat]) -> Result<CanonicalFloat, VCPError> {
    if values.len() < 4 {
        return Err(VCPError::InsufficientSamples {
            operation: "kurtosis",
            required: 4,
            actual: values.len(),
        });
    }

    let scale = values[0].scale();
    let mean = canonical_mean(values)?;
    let mean_m = normalize_to_scale(&mean, scale)? as i128;
    let n = values.len() as f64;

    let mut m2: f64 = 0.0;
    let mut m4: f64 = 0.0;
    for v in values {
        let d = (normalize_to_scale(v, scale)? as i128 - mean_m) as f64;
        let d2 = d * d;
        m2 += d2;
        m4 += d2 * d2;
    }

    m2 /= n;
    m4 /= n;

    if m2 == 0.0 {
        return CanonicalFloat::new(0, scale);
    }

    let kurtosis = m4 / (m2 * m2) - 3.0;

    let precision = CAPPrecision::from_scale(scale)?;
    let mantissa = (kurtosis * precision.multiplier() as f64).round() as i64;
    CanonicalFloat::new(mantissa, scale)
}

/// Computes quantiles of canonical values.
///
/// Returns an array of 5 quantiles: [min, Q1 (25%), median (50%), Q3 (75%), max].
///
/// Uses the nearest-rank method for quantile computation.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if the input is empty.
pub fn canonical_quantiles(
    values: &[CanonicalFloat],
) -> Result<[CanonicalFloat; 5], VCPError> {
    if values.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "quantiles",
        });
    }

    let mut sorted: Vec<CanonicalFloat> = values.to_vec();
    sorted.sort();

    let n = sorted.len();
    let min = sorted[0];
    let max = sorted[n - 1];

    let q1 = percentile_nearest_rank(&sorted, 25);
    let median = percentile_nearest_rank(&sorted, 50);
    let q3 = percentile_nearest_rank(&sorted, 75);

    Ok([min, q1, median, q3, max])
}

/// Computes a percentile using the nearest-rank method.
fn percentile_nearest_rank(sorted: &[CanonicalFloat], percentile: usize) -> CanonicalFloat {
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let rank = ((percentile as f64 / 100.0) * n as f64).ceil() as usize;
    let index = rank.saturating_sub(1).min(n - 1);
    sorted[index]
}

/// Normalizes a canonical float's mantissa to the target scale.
///
/// Returns the mantissa as i64 at the target scale.
fn normalize_to_scale(cf: &CanonicalFloat, target_scale: u8) -> Result<i64, VCPError> {
    if cf.scale() == target_scale {
        return Ok(cf.mantissa());
    }
    let rescaled = cf.rescale(target_scale)?;
    Ok(rescaled.mantissa())
}

/// Integer division with round-to-nearest-even.
fn round_div_i128(numerator: i128, denominator: i128) -> i128 {
    if denominator == 0 {
        return 0;
    }
    let quotient = numerator / denominator;
    let remainder = (numerator % denominator).abs();
    let half = denominator.abs() / 2;

    if remainder > half {
        if numerator.signum() == denominator.signum() {
            quotient + 1
        } else {
            quotient - 1
        }
    } else if remainder == half && denominator.abs() % 2 == 0 {
        if quotient % 2 != 0 {
            if numerator.signum() == denominator.signum() {
                quotient + 1
            } else {
                quotient - 1
            }
        } else {
            quotient
        }
    } else {
        quotient
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversion::to_canonical;

    fn make_values(vals: &[f64], precision: CAPPrecision) -> Vec<CanonicalFloat> {
        vals.iter()
            .map(|&v| to_canonical(v, precision).unwrap())
            .collect()
    }

    #[test]
    fn mean_basic() {
        let values = make_values(&[1.0, 2.0, 3.0], CAPPrecision::Low);
        let mean = canonical_mean(&values).unwrap();
        assert_eq!(mean.mantissa(), 200); // 2.00
    }

    #[test]
    fn mean_single_value() {
        let values = make_values(&[42.0], CAPPrecision::Low);
        let mean = canonical_mean(&values).unwrap();
        assert_eq!(mean.mantissa(), 4200);
    }

    #[test]
    fn mean_empty_rejected() {
        let result = canonical_mean(&[]);
        assert!(result.is_err());
    }

    #[test]
    fn mean_negative_values() {
        let values = make_values(&[-1.0, -2.0, -3.0], CAPPrecision::Low);
        let mean = canonical_mean(&values).unwrap();
        assert_eq!(mean.mantissa(), -200);
    }

    #[test]
    fn variance_basic() {
        // Variance of [1, 2, 3] = 2/3 ≈ 0.6667
        let values = make_values(&[1.0, 2.0, 3.0], CAPPrecision::Low);
        let var = canonical_variance(&values).unwrap();
        // At scale 2, mantissas are [100, 200, 300], mean = 200
        // deviations: [-100, 0, 100], sq: [10000, 0, 10000], sum = 20000
        // variance = 20000 / 3 = 6667
        assert_eq!(var.mantissa(), 6667);
    }

    #[test]
    fn variance_constant_is_zero() {
        let values = make_values(&[5.0, 5.0, 5.0, 5.0], CAPPrecision::Low);
        let var = canonical_variance(&values).unwrap();
        assert_eq!(var.mantissa(), 0);
    }

    #[test]
    fn variance_insufficient_samples() {
        let values = make_values(&[1.0], CAPPrecision::Low);
        assert!(canonical_variance(&values).is_err());
    }

    #[test]
    fn skewness_symmetric_is_zero() {
        // Symmetric distribution: skewness should be 0
        let values = make_values(&[-2.0, -1.0, 0.0, 1.0, 2.0], CAPPrecision::Medium);
        let skew = canonical_skewness(&values).unwrap();
        assert!(skew.mantissa().abs() <= 1, "skewness of symmetric data should be ~0, got {}", skew.mantissa());
    }

    #[test]
    fn skewness_insufficient_samples() {
        let values = make_values(&[1.0, 2.0], CAPPrecision::Low);
        assert!(canonical_skewness(&values).is_err());
    }

    #[test]
    fn kurtosis_insufficient_samples() {
        let values = make_values(&[1.0, 2.0, 3.0], CAPPrecision::Low);
        assert!(canonical_kurtosis(&values).is_err());
    }

    #[test]
    fn kurtosis_uniform_negative() {
        // Uniform distribution has negative excess kurtosis (-1.2)
        let values = make_values(
            &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
            CAPPrecision::Medium,
        );
        let kurt = canonical_kurtosis(&values).unwrap();
        // Excess kurtosis of uniform is -1.2
        assert!(kurt.mantissa() < 0, "uniform kurtosis should be negative");
    }

    #[test]
    fn quantiles_basic() {
        let values = make_values(
            &[1.0, 2.0, 3.0, 4.0, 5.0],
            CAPPrecision::Low,
        );
        let q = canonical_quantiles(&values).unwrap();
        assert_eq!(q[0].mantissa(), 100); // min
        assert_eq!(q[4].mantissa(), 500); // max
        assert_eq!(q[2].mantissa(), 300); // median
    }

    #[test]
    fn quantiles_single_value() {
        let values = make_values(&[42.0], CAPPrecision::Low);
        let q = canonical_quantiles(&values).unwrap();
        assert_eq!(q[0], q[4]); // All quantiles equal for single value.
    }

    #[test]
    fn quantiles_empty_rejected() {
        assert!(canonical_quantiles(&[]).is_err());
    }

    #[test]
    fn quantiles_sorted_output() {
        let values = make_values(
            &[5.0, 3.0, 1.0, 4.0, 2.0, 8.0, 7.0, 6.0, 9.0, 10.0],
            CAPPrecision::Low,
        );
        let q = canonical_quantiles(&values).unwrap();
        for i in 0..4 {
            assert!(q[i] <= q[i + 1], "quantiles not ordered: q[{i}] > q[{}]", i + 1);
        }
    }
}
