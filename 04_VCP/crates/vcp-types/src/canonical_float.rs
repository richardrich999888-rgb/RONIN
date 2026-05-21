//! Canonical floating-point representation for deterministic cross-platform arithmetic.
//!
//! Implements the Canonical Arithmetic Protocol (CAP, Section 11) which represents
//! all floating-point values as `(mantissa: i64, scale: u8)` pairs where
//! `value = mantissa × 10^(-scale)`.
//!
//! ## Mathematical Invariant
//!
//! For a given precision level, `to_canonical(x).value() ≈ x` with the error
//! bounded by `0.5 × 10^(-scale)` (round-to-nearest-even). All comparison
//! and arithmetic operations use pure integer math — no floating-point is
//! involved in any comparison path.
//!
//! ## Why This Exists
//!
//! IEEE 754 floating-point is non-deterministic across platforms (different
//! rounding modes, extended precision, fused multiply-add). VCP requires
//! bit-exact agreement on whether two values are "equal" for verification.

use crate::errors::VCPError;
use core::fmt;

/// Precision levels for canonical float conversion.
///
/// Each level corresponds to a decimal scale (number of decimal places).
/// Higher precision costs more storage and computation but captures finer detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum CAPPrecision {
    /// 2 decimal places (scale = 2). Suitable for coarse metrics.
    Low = 2,
    /// 4 decimal places (scale = 4). Default for most statistics.
    Medium = 4,
    /// 6 decimal places (scale = 6). For activation values.
    High = 6,
    /// 8 decimal places (scale = 8). For high-precision comparisons.
    VeryHigh = 8,
    /// 12 decimal places (scale = 12). Maximum precision, for cryptographic thresholds.
    Ultra = 12,
}

impl CAPPrecision {
    /// Returns the decimal scale for this precision level.
    pub fn scale(self) -> u8 {
        self as u8
    }

    /// Returns the power-of-10 multiplier for this scale.
    ///
    /// This is `10^scale` as an `i128` to avoid overflow during conversion.
    pub fn multiplier(self) -> i128 {
        let mut result: i128 = 1;
        for _ in 0..self.scale() {
            result *= 10;
        }
        result
    }

    /// Creates a precision from a raw scale value.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidPrecision` if the scale doesn't match a valid level.
    pub fn from_scale(scale: u8) -> Result<Self, VCPError> {
        match scale {
            2 => Ok(Self::Low),
            4 => Ok(Self::Medium),
            6 => Ok(Self::High),
            8 => Ok(Self::VeryHigh),
            12 => Ok(Self::Ultra),
            _ => Err(VCPError::InvalidPrecision { scale }),
        }
    }
}

/// A floating-point value in canonical (deterministic) form.
///
/// Represents `value = mantissa × 10^(-scale)` using pure integer storage.
/// Two `CanonicalFloat` values can be compared deterministically by normalizing
/// to a common scale and comparing mantissas.
///
/// ## Invariants
///
/// - `scale` is always a valid `CAPPrecision` scale value (2, 4, 6, 8, or 12).
/// - `mantissa` fits in `i64` (−9,223,372,036,854,775,808 to 9,223,372,036,854,775,807).
/// - Constructed only via `to_canonical()` or `new()`, both of which validate inputs.
#[derive(Clone, Copy)]
pub struct CanonicalFloat {
    mantissa: i64,
    scale: u8,
}

impl CanonicalFloat {
    /// Creates a new `CanonicalFloat` with the given mantissa and scale.
    ///
    /// # Errors
    ///
    /// Returns `VCPError::InvalidPrecision` if `scale` is not a valid `CAPPrecision`.
    pub fn new(mantissa: i64, scale: u8) -> Result<Self, VCPError> {
        // Validate that scale is a recognized precision level.
        CAPPrecision::from_scale(scale)?;
        Ok(Self { mantissa, scale })
    }

    /// Returns the integer mantissa.
    pub fn mantissa(self) -> i64 {
        self.mantissa
    }

    /// Returns the decimal scale.
    pub fn scale(self) -> u8 {
        self.scale
    }

    /// Converts back to an `f64` approximation.
    ///
    /// This is lossy (f64 cannot represent all canonical values exactly)
    /// and should only be used for display or approximate computation,
    /// never for verification comparisons.
    pub fn to_f64(self) -> f64 {
        let divisor = 10f64.powi(self.scale as i32);
        self.mantissa as f64 / divisor
    }

    /// Returns the canonical float representing zero at the given precision.
    pub fn zero(precision: CAPPrecision) -> Self {
        Self {
            mantissa: 0,
            scale: precision.scale(),
        }
    }

    /// Returns true if this value is zero.
    pub fn is_zero(self) -> bool {
        self.mantissa == 0
    }

    /// Returns the absolute value.
    pub fn abs(self) -> Self {
        Self {
            mantissa: self.mantissa.saturating_abs(),
            scale: self.scale,
        }
    }

    /// Negates the value.
    pub fn negate(self) -> Self {
        Self {
            mantissa: self.mantissa.saturating_neg(),
            scale: self.scale,
        }
    }

    /// Rescales this value to a target scale.
    ///
    /// If the target scale is higher (more decimal places), multiplies the mantissa.
    /// If lower, divides with rounding. Returns `Err` on overflow.
    pub fn rescale(self, target_scale: u8) -> Result<Self, VCPError> {
        CAPPrecision::from_scale(target_scale)?;
        if self.scale == target_scale {
            return Ok(self);
        }

        let mantissa_128 = self.mantissa as i128;
        let result = if target_scale > self.scale {
            let scale_diff = target_scale - self.scale;
            let mut factor: i128 = 1;
            for _ in 0..scale_diff {
                factor *= 10;
            }
            mantissa_128.checked_mul(factor)
        } else {
            let scale_diff = self.scale - target_scale;
            let mut factor: i128 = 1;
            for _ in 0..scale_diff {
                factor *= 10;
            }
            // Round-to-nearest-even
            Some(round_div_i128(mantissa_128, factor))
        };

        match result {
            Some(m) if m >= i64::MIN as i128 && m <= i64::MAX as i128 => {
                Ok(Self {
                    mantissa: m as i64,
                    scale: target_scale,
                })
            }
            _ => Err(VCPError::CanonicalOverflow {
                description: format!(
                    "rescale mantissa {} from scale {} to {}",
                    self.mantissa, self.scale, target_scale
                ),
            }),
        }
    }
}

/// Divides `numerator` by `denominator` with round-to-nearest-even.
///
/// This is the IEEE 754 default rounding mode, applied to integer division.
fn round_div_i128(numerator: i128, denominator: i128) -> i128 {
    if denominator == 0 {
        return 0; // Caller ensures this doesn't happen via scale validation.
    }
    let quotient = numerator / denominator;
    let remainder = (numerator % denominator).abs();
    let half_denom = denominator.abs() / 2;

    if remainder > half_denom {
        // Round away from zero
        if numerator >= 0 {
            quotient + 1
        } else {
            quotient - 1
        }
    } else if remainder == half_denom && denominator.abs() % 2 == 0 {
        // Exact half — round to even
        if quotient % 2 != 0 {
            if numerator >= 0 {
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

impl PartialEq for CanonicalFloat {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == core::cmp::Ordering::Equal
    }
}

impl Eq for CanonicalFloat {}

impl core::hash::Hash for CanonicalFloat {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        // Normalize to the maximum possible scale (12) for a canonical hash.
        // This ensures that values representing the same number at different
        // scales produce the same hash.
        let max_scale: u8 = 12;
        let norm = rescale_mantissa_i128(self.mantissa as i128, self.scale, max_scale);
        norm.hash(state);
    }
}

impl fmt::Debug for CanonicalFloat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "CF({} × 10^-{})", self.mantissa, self.scale)
    }
}

impl fmt::Display for CanonicalFloat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.prec$}", self.to_f64(), prec = self.scale as usize)
    }
}

impl PartialOrd for CanonicalFloat {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for CanonicalFloat {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        // Normalize to max scale for comparison
        let max_scale = self.scale.max(other.scale);
        let self_norm = rescale_mantissa_i128(self.mantissa as i128, self.scale, max_scale);
        let other_norm = rescale_mantissa_i128(other.mantissa as i128, other.scale, max_scale);
        self_norm.cmp(&other_norm)
    }
}

/// Rescales a mantissa from `from_scale` to `to_scale` in i128 space.
/// Assumes `to_scale >= from_scale`.
fn rescale_mantissa_i128(mantissa: i128, from_scale: u8, to_scale: u8) -> i128 {
    if to_scale <= from_scale {
        return mantissa;
    }
    let diff = to_scale - from_scale;
    let mut factor: i128 = 1;
    for _ in 0..diff {
        factor *= 10;
    }
    mantissa * factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_scale_values() {
        assert_eq!(CAPPrecision::Low.scale(), 2);
        assert_eq!(CAPPrecision::Medium.scale(), 4);
        assert_eq!(CAPPrecision::High.scale(), 6);
        assert_eq!(CAPPrecision::VeryHigh.scale(), 8);
        assert_eq!(CAPPrecision::Ultra.scale(), 12);
    }

    #[test]
    fn precision_multiplier() {
        assert_eq!(CAPPrecision::Low.multiplier(), 100);
        assert_eq!(CAPPrecision::Medium.multiplier(), 10_000);
        assert_eq!(CAPPrecision::High.multiplier(), 1_000_000);
        assert_eq!(CAPPrecision::Ultra.multiplier(), 1_000_000_000_000);
    }

    #[test]
    fn precision_roundtrip() {
        for &p in &[CAPPrecision::Low, CAPPrecision::Medium, CAPPrecision::High,
                     CAPPrecision::VeryHigh, CAPPrecision::Ultra] {
            assert_eq!(CAPPrecision::from_scale(p.scale()).unwrap(), p);
        }
    }

    #[test]
    fn invalid_precision_rejected() {
        assert!(CAPPrecision::from_scale(0).is_err());
        assert!(CAPPrecision::from_scale(1).is_err());
        assert!(CAPPrecision::from_scale(3).is_err());
        assert!(CAPPrecision::from_scale(5).is_err());
        assert!(CAPPrecision::from_scale(7).is_err());
        assert!(CAPPrecision::from_scale(10).is_err());
    }

    #[test]
    fn canonical_float_new_valid_scale() {
        let cf = CanonicalFloat::new(12345, 4).unwrap();
        assert_eq!(cf.mantissa(), 12345);
        assert_eq!(cf.scale(), 4);
    }

    #[test]
    fn canonical_float_new_invalid_scale() {
        assert!(CanonicalFloat::new(0, 3).is_err());
    }

    #[test]
    fn canonical_float_to_f64() {
        let cf = CanonicalFloat::new(31416, 4).unwrap();
        #[allow(clippy::approx_constant)]
        let expected = 3.1416;
        assert!((cf.to_f64() - expected).abs() < 1e-10);
    }

    #[test]
    fn canonical_float_zero() {
        let z = CanonicalFloat::zero(CAPPrecision::Medium);
        assert!(z.is_zero());
        assert_eq!(z.to_f64(), 0.0);
    }

    #[test]
    fn canonical_float_abs() {
        let neg = CanonicalFloat::new(-500, 2).unwrap();
        let pos = neg.abs();
        assert_eq!(pos.mantissa(), 500);
    }

    #[test]
    fn canonical_float_negate() {
        let pos = CanonicalFloat::new(500, 2).unwrap();
        let neg = pos.negate();
        assert_eq!(neg.mantissa(), -500);
    }

    #[test]
    fn canonical_float_ordering() {
        let a = CanonicalFloat::new(100, 2).unwrap(); // 1.00
        let b = CanonicalFloat::new(200, 2).unwrap(); // 2.00
        assert!(a < b);
    }

    #[test]
    fn canonical_float_cross_scale_ordering() {
        let a = CanonicalFloat::new(10000, 4).unwrap(); // 1.0000
        let b = CanonicalFloat::new(100, 2).unwrap();   // 1.00
        assert_eq!(a, b);
    }

    #[test]
    fn canonical_float_rescale_up() {
        let cf = CanonicalFloat::new(100, 2).unwrap(); // 1.00
        let rescaled = cf.rescale(4).unwrap();
        assert_eq!(rescaled.mantissa(), 10000); // 1.0000
        assert_eq!(rescaled.scale(), 4);
    }

    #[test]
    fn canonical_float_rescale_down() {
        let cf = CanonicalFloat::new(12345, 4).unwrap(); // 1.2345
        let rescaled = cf.rescale(2).unwrap();
        // 12345 / 100 = 123.45, rounds to 123 (nearest-even: .45 < .5)
        assert_eq!(rescaled.mantissa(), 123); // 1.23
    }

    #[test]
    fn round_div_i128_half_to_even() {
        // 150 / 100 = 1.5 → round to 2 (nearest even)
        assert_eq!(round_div_i128(150, 100), 2);
        // 250 / 100 = 2.5 → round to 2 (nearest even)
        assert_eq!(round_div_i128(250, 100), 2);
        // 350 / 100 = 3.5 → round to 4 (nearest even)
        assert_eq!(round_div_i128(350, 100), 4);
    }

    #[test]
    fn debug_format() {
        let cf = CanonicalFloat::new(31416, 4).unwrap();
        assert_eq!(format!("{cf:?}"), "CF(31416 × 10^-4)");
    }
}
