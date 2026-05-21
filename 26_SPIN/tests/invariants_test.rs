//! Comprehensive Unit Tests for Invariants
//! 
//! Tests certification and formal invariant verification

use spin::invariants::{
    verify_alignment_monotonicity,
    verify_alignment_symmetry,
    verify_alignment_reflexivity,
    verify_phase_wraparound,
    verify_drift_bounds,
    verify_deterministic_evolution,
    certify_spin_compliance,
    SPIN256_N, SPIN256_M, MAX_DRIFT,
    canonical_phases,
};
use spin::SpinState;

// ============================================================================
// SECTION 1: Alignment Monotonicity Tests
// ============================================================================

#[test]
fn test_monotonicity_same_phase() {
    let a = SpinState::new(100, 256, 256, 256);
    let b = SpinState::new(100, 256, 256, 256);
    
    assert!(verify_alignment_monotonicity(&a, &b));
}

#[test]
fn test_monotonicity_different_phases() {
    let a = SpinState::new(50, 256, 256, 256);
    let b = SpinState::new(100, 256, 256, 256);
    
    assert!(verify_alignment_monotonicity(&a, &b));
}

#[test]
fn test_monotonicity_opposite_phases() {
    let a = SpinState::new(0, 256, 256, 256);
    let b = SpinState::new(128, 256, 256, 256);
    
    assert!(verify_alignment_monotonicity(&a, &b));
}

#[test]
fn test_monotonicity_all_canonical_pairs() {
    let phases = [0, 64, 128, 192, 255];
    
    for &p1 in &phases {
        for &p2 in &phases {
            let a = SpinState::new(p1, 256, 256, 256);
            let b = SpinState::new(p2, 256, 256, 256);
            
            assert!(
                verify_alignment_monotonicity(&a, &b),
                "Monotonicity failed for phases {} and {}", p1, p2
            );
        }
    }
}

// ============================================================================
// SECTION 2: Alignment Symmetry Tests
// ============================================================================

#[test]
fn test_symmetry_basic() {
    let a = SpinState::new(50, 256, 256, 256);
    let b = SpinState::new(60, 256, 256, 256);
    
    for threshold in [0, 5, 10, 15, 20, 50, 100] {
        assert!(
            verify_alignment_symmetry(&a, &b, threshold),
            "Symmetry failed at threshold {}", threshold
        );
    }
}

#[test]
fn test_symmetry_wraparound() {
    let a = SpinState::new(5, 256, 256, 256);
    let b = SpinState::new(250, 256, 256, 256);
    
    for threshold in [0, 5, 10, 15, 20] {
        assert!(verify_alignment_symmetry(&a, &b, threshold));
    }
}

#[test]
fn test_symmetry_all_pairs() {
    for p1 in (0..256).step_by(32) {
        for p2 in (0..256).step_by(32) {
            let a = SpinState::new(p1 as u16, 256, 256, 256);
            let b = SpinState::new(p2 as u16, 256, 256, 256);
            
            for threshold in [0, 10, 50, 100, 128] {
                assert!(
                    verify_alignment_symmetry(&a, &b, threshold),
                    "Symmetry failed for {} and {} at threshold {}", p1, p2, threshold
                );
            }
        }
    }
}

// ============================================================================
// SECTION 3: Alignment Reflexivity Tests
// ============================================================================

#[test]
fn test_reflexivity_all_phases() {
    for phase in (0..256).step_by(16) {
        let state = SpinState::new(phase as u16, 256, 256, 256);
        assert!(
            verify_alignment_reflexivity(&state),
            "Reflexivity failed at phase {}", phase
        );
    }
}

#[test]
fn test_reflexivity_boundary_phases() {
    for phase in [0, 1, 127, 128, 254, 255] {
        let state = SpinState::new(phase, 256, 256, 256);
        assert!(verify_alignment_reflexivity(&state));
    }
}

// ============================================================================
// SECTION 4: Phase Wraparound Tests
// ============================================================================

#[test]
fn test_phase_wraparound_invariant() {
    assert!(verify_phase_wraparound());
}

#[test]
fn test_manual_wraparound_verification() {
    let a = SpinState::new(0, 256, 256, 256);
    let b = SpinState::new(255, 256, 256, 256);
    
    // Distance via wraparound should be 1, not 255
    assert!(a.is_aligned(&b, 1));
    assert!(b.is_aligned(&a, 1));
}

#[test]
fn test_wraparound_both_directions() {
    // Test both edge cases
    let zero = SpinState::new(0, 256, 256, 256);
    let max = SpinState::new(255, 256, 256, 256);
    let one = SpinState::new(1, 256, 256, 256);
    
    // 0 and 255 are 1 step apart
    assert!(zero.is_aligned(&max, 1));
    
    // 0 and 1 are 1 step apart
    assert!(zero.is_aligned(&one, 1));
    
    // 255 and 1 are 2 steps apart via 0
    assert!(max.is_aligned(&one, 2));
}

// ============================================================================
// SECTION 5: Drift Bounds Tests
// ============================================================================

#[test]
fn test_drift_within_bounds() {
    let before = SpinState::new(100, 256, 256, 256);
    let after = SpinState::new(150, 256, 256, 256);
    
    assert!(verify_drift_bounds(&before, &after));
}

#[test]
fn test_drift_at_max() {
    let before = SpinState::new(100, 256, 256, 256);
    let after = SpinState::new(100 + MAX_DRIFT, 256, 256, 256);
    
    assert!(verify_drift_bounds(&before, &after));
}

#[test]
fn test_drift_exceeds_bounds() {
    let before = SpinState::new(100, 256, 256, 256);
    let after = SpinState::new(100 + MAX_DRIFT + 10, 256, 256, 256);
    
    assert!(!verify_drift_bounds(&before, &after));
}

#[test]
fn test_drift_wraparound() {
    let before = SpinState::new(250, 256, 256, 256);
    let after = SpinState::new(10, 256, 256, 256);
    
    // Actual drift via wraparound: 256 - 240 = 16
    assert!(verify_drift_bounds(&before, &after));
}

// ============================================================================
// SECTION 6: Deterministic Evolution Tests
// ============================================================================

#[test]
fn test_deterministic_identity() {
    let state = SpinState::new(50, 100, 256, 256);
    
    let identity = |s: SpinState| s;
    
    assert!(verify_deterministic_evolution(state, identity));
}

#[test]
fn test_deterministic_phase_shift() {
    let state = SpinState::new(50, 100, 256, 256);
    
    let shift = |s: SpinState| SpinState::new((s.phase + 10) % 256, s.amplitude, s.n, s.m);
    
    assert!(verify_deterministic_evolution(state, shift));
}

#[test]
fn test_deterministic_amplitude_change() {
    let state = SpinState::new(50, 100, 256, 256);
    
    let amp_change = |s: SpinState| SpinState::new(s.phase, s.amplitude / 2, s.n, s.m);
    
    assert!(verify_deterministic_evolution(state, amp_change));
}

// ============================================================================
// SECTION 7: Certification Tests
// ============================================================================

#[test]
fn test_full_certification() {
    let result = certify_spin_compliance();
    
    assert!(result.compliant, "Certification failed: {:?}", result.failures);
    assert_eq!(result.version, "SPIN-256-v1.0");
    assert!(result.failures.is_empty());
}

#[test]
fn test_certification_version() {
    let result = certify_spin_compliance();
    
    assert!(result.version.starts_with("SPIN"));
    assert!(result.version.contains("256"));
}

// ============================================================================
// SECTION 8: Constants Tests
// ============================================================================

#[test]
fn test_spin_constants() {
    assert_eq!(SPIN256_N, 256);
    assert_eq!(SPIN256_M, 256);
    assert!(MAX_DRIFT > 0);
    assert!(MAX_DRIFT < 256);
}

#[test]
fn test_canonical_phases() {
    assert_eq!(canonical_phases::ZERO, 0);
    assert_eq!(canonical_phases::QUARTER, 64);
    assert_eq!(canonical_phases::HALF, 128);
    assert_eq!(canonical_phases::THREE_QUARTER, 192);
    assert_eq!(canonical_phases::UNIT % SPIN256_N, 0);
}

#[test]
fn test_canonical_phase_relationships() {
    // Quarter phases should divide circle evenly
    assert_eq!(canonical_phases::QUARTER * 4, SPIN256_N);
    
    // Half should be halfway
    assert_eq!(canonical_phases::HALF, SPIN256_N / 2);
}

// ============================================================================
// SECTION 9: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_monotonicity_check() {
    let a = SpinState::new(100, 256, 256, 256);
    let b = SpinState::new(150, 256, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..10_000 {
        std::hint::black_box(verify_alignment_monotonicity(&a, &b));
    }
    let elapsed = start.elapsed();
    
    println!("10K monotonicity checks: {:?}", elapsed);
    assert!(elapsed.as_millis() < 2000, "Performance regression");
}

#[test]
fn benchmark_full_certification() {
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(certify_spin_compliance());
    }
    let elapsed = start.elapsed();
    
    println!("100 full certifications: {:?}", elapsed);
    assert!(elapsed.as_millis() < 5000, "Performance regression");
}

// ============================================================================
// SECTION 10: Edge Case Tests
// ============================================================================

#[test]
fn test_zero_amplitude_states() {
    let a = SpinState::new(50, 0, 256, 256);
    let b = SpinState::new(100, 0, 256, 256);
    
    assert!(verify_alignment_monotonicity(&a, &b));
    assert!(verify_alignment_symmetry(&a, &b, 50));
}

#[test]
fn test_zero_drift() {
    let before = SpinState::new(100, 256, 256, 256);
    let after = SpinState::new(100, 256, 256, 256);
    
    assert!(verify_drift_bounds(&before, &after));
}
