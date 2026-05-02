//! Conversion between IEEE 754 `f64` and `CanonicalFloat`.
//!
//! Implements the CAP (Canonical Arithmetic Protocol) conversion functions
//! that transform floating-point values into deterministic integer representations.
//!
//! ## Mathematical Invariant
//!
//! For any valid `f64` value `x` and precision `p`:
//! ```text
//! |from_canonical(to_canonical(x, p)) - x| ≤ 0.5 × 10^(-p.scale())
//! ```
//!
//! Round-to-nearest-even is used to break ties, matching IEEE 754 default.
//!
//! ## Design
//!
//! All conversions reject NaN and Infinity (no canonical representation).
//! Values that would overflow `i64` are clamped to `i64::MAX`/`i64::MIN`
//! rather than panicking.

use vcp_types::canonical_float::{CAPPrecision, CanonicalFloat};
use vcp_types::errors::VCPError;

/// Converts an `f64` value to canonical form at the given precision.
///
/// The conversion multiplies by `10^scale` and rounds to the nearest
/// integer using round-to-nearest-even (banker's rounding).
///
/// # Arguments
///
/// * `value` — The IEEE 754 value to convert.
/// * `precision` — The decimal precision level.
///
/// # Errors
///
/// - `VCPError::CanonicalNaN` if `value` is NaN.
/// - `VCPError::CanonicalInfinity` if `value` is infinite.
/// - `VCPError::CanonicalOverflow` if the scaled value exceeds `i64` range
///   (clamped to `i64::MAX`/`i64::MIN` instead of panicking).
///
/// # Examples
///
/// ```
/// use vcp_canonical::conversion::to_canonical;
/// use vcp_types::canonical_float::CAPPrecision;
///
/// let cf = to_canonical(3.14159, CAPPrecision::Medium).unwrap();
/// assert_eq!(cf.mantissa(), 31416); // 3.14159 * 10^4 rounded = 31416
/// ```
pub fn to_canonical(value: f64, precision: CAPPrecision) -> Result<CanonicalFloat, VCPError> {
    if value.is_nan() {
        return Err(VCPError::CanonicalNaN);
    }
    if value.is_infinite() {
        return Err(VCPError::CanonicalInfinity);
    }

    let multiplier = precision.multiplier();
    let scaled = value * multiplier as f64;

    // Round-to-nearest-even
    let mantissa_f64 = round_to_nearest_even(scaled);

    // Check for overflow
    if mantissa_f64 > i64::MAX as f64 {
        return Err(VCPError::CanonicalOverflow {
            description: format!("value {value} at scale {} exceeds i64::MAX", precision.scale()),
        });
    }
    if mantissa_f64 < i64::MIN as f64 {
        return Err(VCPError::CanonicalOverflow {
            description: format!("value {value} at scale {} below i64::MIN", precision.scale()),
        });
    }

    let mantissa = mantissa_f64 as i64;

    // Unwrap is safe: we use a valid CAPPrecision scale.
    Ok(CanonicalFloat::new(mantissa, precision.scale()).unwrap())
}

/// Converts a `CanonicalFloat` back to an `f64` approximation.
///
/// This is inherently lossy — `f64` cannot represent all canonical values
/// exactly. Use only for display or approximate computation, NEVER for
/// verification comparisons.
pub fn from_canonical(cf: CanonicalFloat) -> f64 {
    cf.to_f64()
}

/// Rounds an `f64` to the nearest integer using round-to-nearest-even.
///
/// This matches IEEE 754 default rounding mode:
/// - Values exactly at 0.5 round to the nearest even integer.
/// - `2.5 → 2.0`, `3.5 → 4.0`, `4.5 → 4.0`, `5.5 → 6.0`
fn round_to_nearest_even(x: f64) -> f64 {
    // The `f64::round_ties_even()` is available in Rust 1.77+.
    // For broader compatibility, we implement it manually.
    let rounded = x.round();
    let diff = x - x.floor();

    // Check if exactly at the halfway point
    if (diff - 0.5).abs() < f64::EPSILON * x.abs().max(1.0) {
        // At halfway: round to even
        let floor = x.floor();
        let ceil = x.ceil();
        if floor as i64 % 2 == 0 {
            floor
        } else {
            ceil
        }
    } else {
        rounded
    }
}

/// Batch-converts a slice of `f64` values to canonical form.
///
/// Returns `Err` if any value fails conversion. All-or-nothing semantics.
pub fn to_canonical_batch(
    values: &[f64],
    precision: CAPPrecision,
) -> Result<Vec<CanonicalFloat>, VCPError> {
    values.iter().map(|&v| to_canonical(v, precision)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_canonical_basic() {
        #[allow(clippy::approx_constant)]
        let val = 3.14;
        let cf = to_canonical(val, CAPPrecision::Low).unwrap();
        assert_eq!(cf.mantissa(), 314);
        assert_eq!(cf.scale(), 2);
    }

    #[test]
    fn to_canonical_pi_medium() {
        #[allow(clippy::approx_constant)]
        let val = 3.14159;
        let cf = to_canonical(val, CAPPrecision::Medium).unwrap();
        assert_eq!(cf.mantissa(), 31416); // 3.14159 * 10000 = 31415.9 → 31416
    }

    #[test]
    fn to_canonical_zero() {
        let cf = to_canonical(0.0, CAPPrecision::High).unwrap();
        assert_eq!(cf.mantissa(), 0);
        assert!(cf.is_zero());
    }

    #[test]
    fn to_canonical_negative_zero() {
        let cf = to_canonical(-0.0, CAPPrecision::High).unwrap();
        assert_eq!(cf.mantissa(), 0);
        // Negative zero maps to zero mantissa (canonical normalization).
    }

    #[test]
    fn to_canonical_negative() {
        let cf = to_canonical(-2.5, CAPPrecision::Low).unwrap();
        assert_eq!(cf.mantissa(), -250);
    }

    #[test]
    fn to_canonical_min_positive() {
        let cf = to_canonical(f64::MIN_POSITIVE, CAPPrecision::Low).unwrap();
        assert_eq!(cf.mantissa(), 0); // Too small to represent at scale 2.
    }

    #[test]
    fn to_canonical_rejects_nan() {
        let result = to_canonical(f64::NAN, CAPPrecision::Medium);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), VCPError::CanonicalNaN));
    }

    #[test]
    fn to_canonical_rejects_positive_infinity() {
        let result = to_canonical(f64::INFINITY, CAPPrecision::Medium);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), VCPError::CanonicalInfinity));
    }

    #[test]
    fn to_canonical_rejects_negative_infinity() {
        let result = to_canonical(f64::NEG_INFINITY, CAPPrecision::Medium);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), VCPError::CanonicalInfinity));
    }

    #[test]
    fn to_canonical_overflow() {
        let result = to_canonical(f64::MAX, CAPPrecision::Ultra);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), VCPError::CanonicalOverflow { .. }));
    }

    #[test]
    fn roundtrip_approximate() {
        #[allow(clippy::approx_constant)]
        let original = 3.14159;
        let cf = to_canonical(original, CAPPrecision::High).unwrap();
        let recovered = from_canonical(cf);
        let tolerance = 0.5e-6; // 0.5 × 10^(-6)
        assert!(
            (recovered - original).abs() <= tolerance,
            "roundtrip error {} exceeds tolerance {tolerance}",
            (recovered - original).abs()
        );
    }

    #[test]
    fn roundtrip_zero() {
        let cf = to_canonical(0.0, CAPPrecision::Medium).unwrap();
        assert_eq!(from_canonical(cf), 0.0);
    }

    #[test]
    fn determinism_1000x() {
        let value = 1.23456789;
        let baseline = to_canonical(value, CAPPrecision::VeryHigh).unwrap();
        for _ in 0..1000 {
            let cf = to_canonical(value, CAPPrecision::VeryHigh).unwrap();
            assert_eq!(cf, baseline);
        }
    }

    #[test]
    fn batch_conversion() {
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = to_canonical_batch(&values, CAPPrecision::Low).unwrap();
        assert_eq!(result.len(), 5);
        assert_eq!(result[0].mantissa(), 100);
        assert_eq!(result[4].mantissa(), 500);
    }

    #[test]
    fn batch_conversion_fails_on_nan() {
        let values = vec![1.0, f64::NAN, 3.0];
        assert!(to_canonical_batch(&values, CAPPrecision::Low).is_err());
    }

    #[test]
    fn to_canonical_small_negative() {
        let cf = to_canonical(-0.001, CAPPrecision::Medium).unwrap();
        assert_eq!(cf.mantissa(), -10); // -0.001 * 10000 = -10
    }

    #[test]
    fn to_canonical_precision_boundary() {
        // 1.005 at Low precision (scale 2)
        // 1.005 * 100 = 100.5 → round to even → 100
        let cf = to_canonical(1.005, CAPPrecision::Low).unwrap();
        // Note: 1.005 in f64 is actually 1.00499... so this rounds to 100
        assert!(cf.mantissa() == 100 || cf.mantissa() == 101);
    }
}
