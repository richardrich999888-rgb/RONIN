//! Bekenstein-Bound Model Capacity Checking (BBMCC).
//!
//! Uses the Bekenstein bound — the maximum information content of a
//! physical region — to verify that claimed model sizes are consistent
//! with available hardware.
//!
//! While the Bekenstein bound itself is unreachably large for any
//! practical system, the practical capacity check (required_bits vs
//! available_storage) catches basic model capacity lies.

use crate::constants::{LN_2, PLANCK_HBAR, PI, SPEED_OF_LIGHT};
use crate::errors::PhysicsError;

/// Compute minimum bits required to store a model.
///
/// `required_bits = params × precision_bits`
///
/// This is the strict minimum — actual storage is larger due to
/// model architecture metadata, activation buffers, etc.
pub fn compute_required_bits(params: u64, precision_bits: u8) -> u128 {
    params as u128 * precision_bits as u128
}

/// Verify that claimed hardware has sufficient capacity for claimed model.
///
/// Returns `true` if `available_storage_bytes × 8 >= required_bits`.
pub fn verify_capacity(required_bits: u128, available_storage_bytes: u64) -> bool {
    let available_bits = available_storage_bytes as u128 * 8;
    available_bits >= required_bits
}

/// Compute the theoretical Bekenstein bound for a physical system.
///
/// `S_max = (2π × R × E) / (ℏ × c × ln(2))` [bits]
///
/// This is the absolute physical maximum information content of a
/// sphere of radius R meters containing energy E joules. No physical
/// system can store more information than this.
///
/// # Errors
///
/// Returns `Err(NegativeRadius)` if radius < 0.
/// Returns `Err(NegativeEnergy)` if energy < 0.
pub fn compute_bekenstein_bound(
    radius_meters: f64,
    energy_joules: f64,
) -> Result<f64, PhysicsError> {
    if radius_meters < 0.0 {
        return Err(PhysicsError::NegativeRadius(radius_meters));
    }
    if energy_joules < 0.0 {
        return Err(PhysicsError::NegativeEnergy(energy_joules));
    }

    let numerator = 2.0 * PI * radius_meters * energy_joules;
    let denominator = PLANCK_HBAR * SPEED_OF_LIGHT * LN_2;

    Ok(numerator / denominator)
}

/// Verify that a claimed model fits within the Bekenstein bound of
/// the physical system hosting it.
///
/// This is a sanity check — any practical system is orders of magnitude
/// below the Bekenstein bound. A violation would indicate fabricated
/// system specifications.
pub fn verify_bekenstein_consistency(
    required_bits: u128,
    radius_meters: f64,
    energy_joules: f64,
) -> Result<bool, PhysicsError> {
    let bound = compute_bekenstein_bound(radius_meters, energy_joules)?;
    Ok((required_bits as f64) <= bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_bits_70b_fp16() {
        // 70B params × 16 bits = 1.12 × 10^12 bits ≈ 140 GB
        let bits = compute_required_bits(70_000_000_000, 16);
        assert_eq!(bits, 1_120_000_000_000);
        let gigabytes = bits as f64 / (8.0 * 1e9);
        assert!((gigabytes - 140.0).abs() < 0.1);
    }

    #[test]
    fn required_bits_zero_params() {
        assert_eq!(compute_required_bits(0, 16), 0);
    }

    #[test]
    fn required_bits_zero_precision() {
        assert_eq!(compute_required_bits(70_000_000_000, 0), 0);
    }

    #[test]
    fn required_bits_monotonic() {
        let bits_7b = compute_required_bits(7_000_000_000, 16);
        let bits_70b = compute_required_bits(70_000_000_000, 16);
        let bits_700b = compute_required_bits(700_000_000_000, 16);
        assert!(bits_7b < bits_70b);
        assert!(bits_70b < bits_700b);
    }

    #[test]
    fn required_bits_fp32_is_2x_fp16() {
        let fp16 = compute_required_bits(70_000_000_000, 16);
        let fp32 = compute_required_bits(70_000_000_000, 32);
        assert_eq!(fp32, fp16 * 2);
    }

    #[test]
    fn verify_capacity_sufficient() {
        let bits = compute_required_bits(70_000_000_000, 16); // 1.12 × 10^12 bits
        // 150 GB = 150_000_000_000 bytes
        assert!(verify_capacity(bits, 150_000_000_000));
    }

    #[test]
    fn verify_capacity_insufficient() {
        let bits = compute_required_bits(70_000_000_000, 16); // 140 GB
        // 100 GB = 100_000_000_000 bytes
        assert!(!verify_capacity(bits, 100_000_000_000));
    }

    #[test]
    fn verify_capacity_exact() {
        let bits = compute_required_bits(70_000_000_000, 16); // 1.12 × 10^12 bits
        let bytes_needed = 1_120_000_000_000u64 / 8; // 140_000_000_000 bytes
        assert!(verify_capacity(bits, bytes_needed));
    }

    #[test]
    fn bekenstein_bound_order_of_magnitude() {
        // 1 kg at 1 liter volume (radius ≈ 0.062 m for a sphere)
        // E = mc² = 1.0 × (3 × 10^8)^2 ≈ 9 × 10^16 J
        // S_max ≈ (2π × 0.062 × 9e16) / (1.05e-34 × 3e8 × 0.693) ≈ 1.6 × 10^42 bits
        let radius = 0.062; // meters (1 liter sphere)
        let energy = 9e16; // mc² for 1 kg
        let bound = compute_bekenstein_bound(radius, energy).unwrap();
        assert!(bound > 1e40, "bound {bound} too low");
        assert!(bound < 1e44, "bound {bound} too high");
    }

    #[test]
    fn bekenstein_negative_radius() {
        let result = compute_bekenstein_bound(-1.0, 100.0);
        assert!(matches!(result, Err(PhysicsError::NegativeRadius(_))));
    }

    #[test]
    fn bekenstein_negative_energy() {
        let result = compute_bekenstein_bound(1.0, -100.0);
        assert!(matches!(result, Err(PhysicsError::NegativeEnergy(_))));
    }

    #[test]
    fn bekenstein_zero_radius() {
        let bound = compute_bekenstein_bound(0.0, 100.0).unwrap();
        assert_eq!(bound, 0.0);
    }

    #[test]
    fn bekenstein_zero_energy() {
        let bound = compute_bekenstein_bound(1.0, 0.0).unwrap();
        assert_eq!(bound, 0.0);
    }

    #[test]
    fn bekenstein_consistency_practical_system() {
        // A practical data center rack is far below Bekenstein bound
        let bits = compute_required_bits(70_000_000_000, 16); // ~10^12 bits
        let radius = 1.0; // 1 meter rack
        let energy = 1000.0; // 1 kJ
        let result = verify_bekenstein_consistency(bits, radius, energy).unwrap();
        assert!(result);
    }

    #[test]
    fn bekenstein_monotonic_with_radius() {
        let b1 = compute_bekenstein_bound(0.1, 1000.0).unwrap();
        let b2 = compute_bekenstein_bound(1.0, 1000.0).unwrap();
        assert!(b1 < b2);
    }

    #[test]
    fn bekenstein_monotonic_with_energy() {
        let b1 = compute_bekenstein_bound(1.0, 100.0).unwrap();
        let b2 = compute_bekenstein_bound(1.0, 1000.0).unwrap();
        assert!(b1 < b2);
    }
}
