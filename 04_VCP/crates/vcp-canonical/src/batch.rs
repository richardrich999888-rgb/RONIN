//! Batch operations on canonical float sequences.
//!
//! Provides efficient operations over collections of canonical values,
//! including maximum deviation detection and batch normalization.
//!
//! ## Use Case
//!
//! DVP (Differential Verification Protocol) requires comparing execution
//! outputs element-by-element. Batch operations compute aggregate metrics
//! (max deviation, mean deviation) across entire output vectors.

use vcp_types::canonical_float::CanonicalFloat;
use vcp_types::errors::VCPError;

use crate::comparison::canonical_distance;

/// Computes the maximum element-wise deviation between two canonical float sequences.
///
/// Both sequences must have the same length. Returns the largest absolute
/// difference between corresponding elements, in canonical units.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if either sequence is empty.
/// - `VCPError::InsufficientSamples` if sequences have different lengths.
pub fn max_deviation(
    a: &[CanonicalFloat],
    b: &[CanonicalFloat],
) -> Result<u64, VCPError> {
    if a.is_empty() || b.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "max_deviation",
        });
    }
    if a.len() != b.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "max_deviation (length mismatch)",
            required: a.len(),
            actual: b.len(),
        });
    }

    let mut max_dev: u64 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        let dist = canonical_distance(*x, *y)?;
        if dist > max_dev {
            max_dev = dist;
        }
    }

    Ok(max_dev)
}

/// Computes the mean element-wise deviation between two canonical float sequences.
///
/// # Errors
///
/// Same as `max_deviation`.
pub fn mean_deviation(
    a: &[CanonicalFloat],
    b: &[CanonicalFloat],
) -> Result<u64, VCPError> {
    if a.is_empty() || b.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "mean_deviation",
        });
    }
    if a.len() != b.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "mean_deviation (length mismatch)",
            required: a.len(),
            actual: b.len(),
        });
    }

    let mut sum: u128 = 0;
    for (x, y) in a.iter().zip(b.iter()) {
        let dist = canonical_distance(*x, *y)?;
        sum += dist as u128;
    }

    Ok((sum / a.len() as u128) as u64)
}

/// Checks whether all element-wise deviations are within a given tolerance.
///
/// Returns `true` if every `|a[i] - b[i]| <= tolerance`.
///
/// # Errors
///
/// Same as `max_deviation`.
pub fn all_within_tolerance(
    a: &[CanonicalFloat],
    b: &[CanonicalFloat],
    tolerance: u64,
) -> Result<bool, VCPError> {
    let max_dev = max_deviation(a, b)?;
    Ok(max_dev <= tolerance)
}

/// Sums a sequence of canonical floats.
///
/// Returns the sum at the same scale as the input values.
///
/// # Errors
///
/// - `VCPError::EmptyInput` if the input is empty.
/// - `VCPError::CanonicalOverflow` if the sum overflows i64.
pub fn canonical_sum(values: &[CanonicalFloat]) -> Result<CanonicalFloat, VCPError> {
    if values.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "sum",
        });
    }

    let scale = values[0].scale();
    let mut sum: i128 = 0;
    for v in values {
        // Normalize all to the same scale
        let normalized = if v.scale() == scale {
            v.mantissa() as i128
        } else {
            let rescaled = v.rescale(scale)?;
            rescaled.mantissa() as i128
        };
        sum = sum.checked_add(normalized).ok_or(VCPError::CanonicalOverflow {
            description: "batch sum overflow".to_string(),
        })?;
    }

    if sum > i64::MAX as i128 || sum < i64::MIN as i128 {
        return Err(VCPError::CanonicalOverflow {
            description: format!("sum {sum} exceeds i64 range"),
        });
    }

    CanonicalFloat::new(sum as i64, scale)
}

/// Finds the element-wise minimum of corresponding values.
///
/// Returns a new sequence where each element is `min(a[i], b[i])`.
///
/// # Errors
///
/// Same as `max_deviation`.
pub fn elementwise_min(
    a: &[CanonicalFloat],
    b: &[CanonicalFloat],
) -> Result<Vec<CanonicalFloat>, VCPError> {
    if a.is_empty() || b.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "elementwise_min",
        });
    }
    if a.len() != b.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "elementwise_min (length mismatch)",
            required: a.len(),
            actual: b.len(),
        });
    }

    a.iter()
        .zip(b.iter())
        .map(|(x, y)| Ok(std::cmp::min(*x, *y)))
        .collect()
}

/// Finds the element-wise maximum of corresponding values.
///
/// Returns a new sequence where each element is `max(a[i], b[i])`.
///
/// # Errors
///
/// Same as `max_deviation`.
pub fn elementwise_max(
    a: &[CanonicalFloat],
    b: &[CanonicalFloat],
) -> Result<Vec<CanonicalFloat>, VCPError> {
    if a.is_empty() || b.is_empty() {
        return Err(VCPError::EmptyInput {
            operation: "elementwise_max",
        });
    }
    if a.len() != b.len() {
        return Err(VCPError::InsufficientSamples {
            operation: "elementwise_max (length mismatch)",
            required: a.len(),
            actual: b.len(),
        });
    }

    a.iter()
        .zip(b.iter())
        .map(|(x, y)| Ok(std::cmp::max(*x, *y)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversion::to_canonical;
    use vcp_types::canonical_float::CAPPrecision;

    fn make_seq(vals: &[f64]) -> Vec<CanonicalFloat> {
        vals.iter()
            .map(|&v| to_canonical(v, CAPPrecision::Low).unwrap())
            .collect()
    }

    #[test]
    fn max_deviation_identical() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        let b = make_seq(&[1.0, 2.0, 3.0]);
        assert_eq!(max_deviation(&a, &b).unwrap(), 0);
    }

    #[test]
    fn max_deviation_known() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        let b = make_seq(&[1.0, 2.0, 3.05]);
        // 3.00 vs 3.05 at scale 2 → |300 - 305| = 5
        assert_eq!(max_deviation(&a, &b).unwrap(), 5);
    }

    #[test]
    fn max_deviation_empty() {
        assert!(max_deviation(&[], &[]).is_err());
    }

    #[test]
    fn max_deviation_length_mismatch() {
        let a = make_seq(&[1.0, 2.0]);
        let b = make_seq(&[1.0]);
        assert!(max_deviation(&a, &b).is_err());
    }

    #[test]
    fn mean_deviation_identical() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        assert_eq!(mean_deviation(&a, &a).unwrap(), 0);
    }

    #[test]
    fn mean_deviation_uniform_offset() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        let b = make_seq(&[1.1, 2.1, 3.1]);
        // Each deviation = 10 at scale 2, mean = 10
        assert_eq!(mean_deviation(&a, &b).unwrap(), 10);
    }

    #[test]
    fn all_within_tolerance_pass() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        let b = make_seq(&[1.01, 2.01, 3.01]);
        assert!(all_within_tolerance(&a, &b, 2).unwrap());
    }

    #[test]
    fn all_within_tolerance_fail() {
        let a = make_seq(&[1.0, 2.0, 3.0]);
        let b = make_seq(&[1.0, 2.0, 3.1]);
        assert!(!all_within_tolerance(&a, &b, 5).unwrap());
    }

    #[test]
    fn canonical_sum_basic() {
        let values = make_seq(&[1.0, 2.0, 3.0]);
        let sum = canonical_sum(&values).unwrap();
        assert_eq!(sum.mantissa(), 600); // 6.00
    }

    #[test]
    fn canonical_sum_empty() {
        assert!(canonical_sum(&[]).is_err());
    }

    #[test]
    fn canonical_sum_single() {
        let values = make_seq(&[42.0]);
        let sum = canonical_sum(&values).unwrap();
        assert_eq!(sum.mantissa(), 4200);
    }

    #[test]
    fn elementwise_min_basic() {
        let a = make_seq(&[1.0, 3.0, 5.0]);
        let b = make_seq(&[2.0, 2.0, 6.0]);
        let result = elementwise_min(&a, &b).unwrap();
        assert_eq!(result[0].mantissa(), 100); // min(1, 2) = 1
        assert_eq!(result[1].mantissa(), 200); // min(3, 2) = 2
        assert_eq!(result[2].mantissa(), 500); // min(5, 6) = 5
    }

    #[test]
    fn elementwise_max_basic() {
        let a = make_seq(&[1.0, 3.0, 5.0]);
        let b = make_seq(&[2.0, 2.0, 6.0]);
        let result = elementwise_max(&a, &b).unwrap();
        assert_eq!(result[0].mantissa(), 200); // max(1, 2) = 2
        assert_eq!(result[1].mantissa(), 300); // max(3, 2) = 3
        assert_eq!(result[2].mantissa(), 600); // max(5, 6) = 6
    }
}
