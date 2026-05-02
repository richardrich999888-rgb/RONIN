//! Canonical comparison operations using pure integer arithmetic.
//!
//! All comparisons normalize values to a common scale and operate
//! entirely on integer mantissas. NO floating-point is used in any
//! comparison path, ensuring cross-platform determinism.
//!
//! ## Mathematical Invariant
//!
//! `canonical_equal(a, b, tol)` iff `|a.mantissa - b.mantissa| ≤ tol`
//! after normalizing both to `max(a.scale, b.scale)`. This is an
//! equivalence relation (reflexive, symmetric, but NOT transitive
//! for `tol > 0` — this is intentional and documented).

use vcp_types::canonical_float::CanonicalFloat;
use vcp_types::errors::VCPError;

/// Checks whether two canonical floats are equal within a tolerance.
///
/// Both values are normalized to the larger scale before comparison.
/// The tolerance is in units of the normalized scale (i.e., `tolerance`
/// units of `10^(-max_scale)`).
///
/// # Arguments
///
/// * `a`, `b` — Values to compare.
/// * `tolerance` — Maximum allowed mantissa difference at normalized scale.
///
/// # Note
///
/// This relation is reflexive and symmetric but NOT transitive for `tolerance > 0`.
/// This is mathematically correct for approximate equality.
pub fn canonical_equal(a: CanonicalFloat, b: CanonicalFloat, tolerance: u64) -> bool {
    match canonical_distance(a, b) {
        Ok(distance) => distance <= tolerance,
        Err(_) => false, // Overflow → not equal (fail-closed).
    }
}

/// Computes the absolute distance between two canonical floats.
///
/// Both values are normalized to the larger scale. The distance is
/// the absolute difference of mantissas in units of `10^(-max_scale)`.
///
/// # Errors
///
/// Returns `VCPError::CanonicalOverflow` if normalization overflows `i128`.
pub fn canonical_distance(a: CanonicalFloat, b: CanonicalFloat) -> Result<u64, VCPError> {
    let (norm_a, norm_b) = normalize_pair(a, b)?;
    let diff = (norm_a - norm_b).unsigned_abs();
    if diff > u64::MAX as u128 {
        return Err(VCPError::CanonicalOverflow {
            description: format!(
                "distance overflow: |{norm_a} - {norm_b}| exceeds u64"
            ),
        });
    }
    Ok(diff as u64)
}

/// Compares two canonical floats, returning `Ordering`.
///
/// Uses the same normalization as `canonical_equal` for consistency.
pub fn canonical_cmp(
    a: CanonicalFloat,
    b: CanonicalFloat,
) -> Result<core::cmp::Ordering, VCPError> {
    let (norm_a, norm_b) = normalize_pair(a, b)?;
    Ok(norm_a.cmp(&norm_b))
}

/// Returns true if `a < b` in canonical ordering.
pub fn canonical_less_than(a: CanonicalFloat, b: CanonicalFloat) -> Result<bool, VCPError> {
    let (norm_a, norm_b) = normalize_pair(a, b)?;
    Ok(norm_a < norm_b)
}

/// Normalizes two canonical floats to the same (maximum) scale.
///
/// Returns both mantissas as `i128` at the normalized scale.
fn normalize_pair(a: CanonicalFloat, b: CanonicalFloat) -> Result<(i128, i128), VCPError> {
    let max_scale = a.scale().max(b.scale());

    let norm_a = rescale_mantissa(a.mantissa(), a.scale(), max_scale)?;
    let norm_b = rescale_mantissa(b.mantissa(), b.scale(), max_scale)?;

    Ok((norm_a, norm_b))
}

/// Rescales a mantissa from `from_scale` to `to_scale`.
///
/// Multiplies by `10^(to_scale - from_scale)`.
fn rescale_mantissa(mantissa: i64, from_scale: u8, to_scale: u8) -> Result<i128, VCPError> {
    if to_scale < from_scale {
        // Shouldn't happen if we normalize to max, but handle defensively.
        return Ok(mantissa as i128);
    }
    let diff = to_scale - from_scale;
    let mut factor: i128 = 1;
    for _ in 0..diff {
        factor = factor.checked_mul(10).ok_or(VCPError::CanonicalOverflow {
            description: format!("scale factor overflow: 10^{diff}"),
        })?;
    }
    let result = (mantissa as i128).checked_mul(factor).ok_or(VCPError::CanonicalOverflow {
        description: format!("mantissa {mantissa} × 10^{diff} overflows i128"),
    })?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversion::to_canonical;
    use vcp_types::canonical_float::CAPPrecision;

    #[test]
    fn equal_same_scale() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(100, 2).unwrap();
        assert!(canonical_equal(a, b, 0));
    }

    #[test]
    fn equal_with_tolerance() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(102, 2).unwrap();
        assert!(canonical_equal(a, b, 2));
        assert!(!canonical_equal(a, b, 1));
    }

    #[test]
    fn equal_cross_scale() {
        // 1.00 (scale 2) vs 1.0000 (scale 4)
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(10000, 4).unwrap();
        assert!(canonical_equal(a, b, 0));
    }

    #[test]
    fn reflexivity() {
        let a = CanonicalFloat::new(12345, 4).unwrap();
        assert!(canonical_equal(a, a, 0));
    }

    #[test]
    fn symmetry() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(105, 2).unwrap();
        assert_eq!(canonical_equal(a, b, 5), canonical_equal(b, a, 5));
    }

    #[test]
    fn distance_same_scale() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(150, 2).unwrap();
        assert_eq!(canonical_distance(a, b).unwrap(), 50);
    }

    #[test]
    fn distance_symmetry() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(200, 2).unwrap();
        assert_eq!(
            canonical_distance(a, b).unwrap(),
            canonical_distance(b, a).unwrap()
        );
    }

    #[test]
    fn distance_cross_scale() {
        // 1.01 (scale 2) vs 1.0000 (scale 4)
        // normalize to scale 4: 10100 vs 10000 → distance 100
        let a = CanonicalFloat::new(101, 2).unwrap();
        let b = CanonicalFloat::new(10000, 4).unwrap();
        assert_eq!(canonical_distance(a, b).unwrap(), 100);
    }

    #[test]
    fn less_than_same_scale() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(200, 2).unwrap();
        assert!(canonical_less_than(a, b).unwrap());
        assert!(!canonical_less_than(b, a).unwrap());
    }

    #[test]
    fn less_than_negative() {
        let a = CanonicalFloat::new(-100, 2).unwrap();
        let b = CanonicalFloat::new(100, 2).unwrap();
        assert!(canonical_less_than(a, b).unwrap());
    }

    #[test]
    fn cmp_ordering() {
        let a = CanonicalFloat::new(100, 2).unwrap();
        let b = CanonicalFloat::new(200, 2).unwrap();
        assert_eq!(canonical_cmp(a, b).unwrap(), core::cmp::Ordering::Less);
        assert_eq!(canonical_cmp(b, a).unwrap(), core::cmp::Ordering::Greater);
        assert_eq!(canonical_cmp(a, a).unwrap(), core::cmp::Ordering::Equal);
    }

    #[test]
    fn cross_scale_comparison_from_f64() {
        let a = to_canonical(1.0, CAPPrecision::Low).unwrap();
        let b = to_canonical(1.0, CAPPrecision::High).unwrap();
        assert!(canonical_equal(a, b, 0));
    }

    #[test]
    fn distance_with_zero() {
        let a = CanonicalFloat::new(0, 4).unwrap();
        let b = CanonicalFloat::new(500, 4).unwrap();
        assert_eq!(canonical_distance(a, b).unwrap(), 500);
    }

    #[test]
    fn comparison_preserves_f64_order() {
        let values = [0.1, 0.5, 1.0, 2.5, 10.0, 100.0];
        let canonical: Vec<_> = values
            .iter()
            .map(|&v| to_canonical(v, CAPPrecision::High).unwrap())
            .collect();

        for i in 0..canonical.len() {
            for j in (i + 1)..canonical.len() {
                assert!(
                    canonical_less_than(canonical[i], canonical[j]).unwrap(),
                    "{} should be < {}",
                    values[i],
                    values[j]
                );
            }
        }
    }
}
