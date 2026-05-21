//! Physical constants used for physics-based verification.
//!
//! All values are SI 2019 exact definitions where applicable.
//! These constants are the foundation of verification bounds that
//! cannot be circumvented without violating the laws of physics.

/// Boltzmann constant (J/K) — exact SI 2019 definition.
pub const BOLTZMANN_K: f64 = 1.380_649e-23;

/// Reduced Planck constant ℏ (J·s) — CODATA 2018.
pub const PLANCK_HBAR: f64 = 1.054_571_817e-34;

/// Planck constant h (J·s) — exact SI 2019 definition.
pub const PLANCK_H: f64 = 6.626_070_15e-34;

/// Speed of light (m/s) — exact SI definition.
pub const SPEED_OF_LIGHT: f64 = 299_792_458.0;

/// Natural logarithm of 2.
pub const LN_2: f64 = core::f64::consts::LN_2;

/// Pi — used in Margolus-Levitin formula and Bekenstein bound.
pub const PI: f64 = core::f64::consts::PI;

/// Landauer energy at room temperature (300K): k_B * T * ln(2) joules.
///
/// This is the absolute minimum energy to erase one bit of information
/// at 300 K. Approximately 2.8727 × 10^-21 J.
pub const LANDAUER_300K: f64 = 2.872_7e-21;

/// Margolus-Levitin bound: max operations per second per joule.
///
/// Computed as 4 / h ≈ 6.038 × 10^33.
pub const ML_OPS_PER_JOULE: f64 = 6.038e33;

#[cfg(test)]
#[allow(clippy::assertions_on_constants)]
mod tests {
    use super::*;

    #[test]
    fn planck_h_equals_2pi_hbar() {
        // h = 2π × ℏ
        let computed_h = 2.0 * PI * PLANCK_HBAR;
        let relative_error = ((computed_h - PLANCK_H) / PLANCK_H).abs();
        assert!(
            relative_error < 1e-9,
            "h ≈ 2π×ℏ: computed {computed_h}, expected {PLANCK_H}, relative error {relative_error}"
        );
    }

    #[test]
    fn landauer_300k_matches_formula() {
        // LANDAUER_300K = k_B × 300 × ln(2)
        let computed = BOLTZMANN_K * 300.0 * LN_2;
        let relative_error = ((computed - LANDAUER_300K) / LANDAUER_300K).abs();
        assert!(
            relative_error < 1e-3,
            "Landauer(300K): computed {computed}, expected {LANDAUER_300K}, relative error {relative_error}"
        );
    }

    #[test]
    fn ml_ops_per_joule_matches_formula() {
        // ML_OPS_PER_JOULE = 4 / h
        let computed = 4.0 / PLANCK_H;
        let relative_error = ((computed - ML_OPS_PER_JOULE) / ML_OPS_PER_JOULE).abs();
        assert!(
            relative_error < 1e-3,
            "ML ops/J: computed {computed}, expected {ML_OPS_PER_JOULE}, relative error {relative_error}"
        );
    }

    #[test]
    fn boltzmann_k_correct_magnitude() {
        // k_B should be ~1.38 × 10^-23
        assert!(BOLTZMANN_K > 1.0e-23);
        assert!(BOLTZMANN_K < 2.0e-23);
    }

    #[test]
    fn planck_h_correct_magnitude() {
        // h should be ~6.63 × 10^-34
        assert!(PLANCK_H > 6.0e-34);
        assert!(PLANCK_H < 7.0e-34);
    }

    #[test]
    fn planck_hbar_correct_magnitude() {
        // ℏ should be ~1.05 × 10^-34
        assert!(PLANCK_HBAR > 1.0e-34);
        assert!(PLANCK_HBAR < 1.1e-34);
    }

    #[test]
    fn speed_of_light_exact() {
        assert_eq!(SPEED_OF_LIGHT, 299_792_458.0);
    }

    #[test]
    fn ln_2_correct() {
        let expected = 2.0_f64.ln();
        assert!((LN_2 - expected).abs() < 1e-15);
    }

    #[test]
    fn landauer_300k_correct_magnitude() {
        // Should be ~2.87 × 10^-21
        assert!(LANDAUER_300K > 2.0e-21);
        assert!(LANDAUER_300K < 3.5e-21);
    }

    #[test]
    fn ml_ops_per_joule_correct_magnitude() {
        // Should be ~6.04 × 10^33
        assert!(ML_OPS_PER_JOULE > 5.0e33);
        assert!(ML_OPS_PER_JOULE < 7.0e33);
    }

    #[test]
    fn landauer_increases_with_temperature() {
        // Higher temperature → higher Landauer floor
        let landauer_200k = BOLTZMANN_K * 200.0 * LN_2;
        let landauer_400k = BOLTZMANN_K * 400.0 * LN_2;
        assert!(landauer_200k < LANDAUER_300K);
        assert!(LANDAUER_300K < landauer_400k);
    }

    #[test]
    fn planck_hbar_less_than_planck_h() {
        // ℏ < h always (since 2π > 1)
        assert!(PLANCK_HBAR < PLANCK_H);
    }

    #[test]
    fn constants_are_positive() {
        assert!(BOLTZMANN_K > 0.0);
        assert!(PLANCK_HBAR > 0.0);
        assert!(PLANCK_H > 0.0);
        assert!(SPEED_OF_LIGHT > 0.0);
        assert!(LN_2 > 0.0);
        assert!(LANDAUER_300K > 0.0);
        assert!(ML_OPS_PER_JOULE > 0.0);
        assert!(PI > 0.0);
    }

    #[test]
    fn constants_are_finite() {
        assert!(BOLTZMANN_K.is_finite());
        assert!(PLANCK_HBAR.is_finite());
        assert!(PLANCK_H.is_finite());
        assert!(SPEED_OF_LIGHT.is_finite());
        assert!(LN_2.is_finite());
        assert!(LANDAUER_300K.is_finite());
        assert!(ML_OPS_PER_JOULE.is_finite());
    }
}
