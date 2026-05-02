//! Alignment Test - Verifies phase alignment predicate
//! 
//! Tests the local verification mechanism that replaces global consensus.

use spin::spin_state::SpinState;

const N: u16 = 16;
const M: u16 = 16;

#[test]
fn test_exact_alignment() {
    let a = SpinState::new(5, 16, N, M);
    let b = SpinState::new(5, 16, N, M);
    
    assert!(a.is_aligned(&b, 0));
    println!("✅ Exact alignment detected");
}

#[test]
fn test_threshold_alignment() {
    let a = SpinState::new(5, 16, N, M);
    let b = SpinState::new(6, 16, N, M);  // 1 step away
    
    assert!(!a.is_aligned(&b, 0));  // Not within ε=0
    assert!(a.is_aligned(&b, 1));   // Within ε=1
    assert!(a.is_aligned(&b, 2));   // Within ε=2
    
    println!("✅ Threshold-based alignment works");
}

#[test]
fn test_wraparound_alignment() {
    // Phase 0 and phase 15 are 1 step apart (wraparound)
    let a = SpinState::new(0, 16, N, M);
    let b = SpinState::new(15, 16, N, M);
    
    assert!(a.is_aligned(&b, 1));
    
    // Phase 0 and phase 14 are 2 steps apart
    let c = SpinState::new(14, 16, N, M);
    assert!(!a.is_aligned(&c, 1));
    assert!(a.is_aligned(&c, 2));
    
    println!("✅ Wraparound alignment works");
}

#[test]
fn test_opposite_phases() {
    // Phases 0 and 8 are maximally different (π apart)
    let a = SpinState::new(0, 16, N, M);
    let b = SpinState::new(8, 16, N, M);
    
    assert!(!a.is_aligned(&b, N/2 - 1));  // Just under half
    assert!(a.is_aligned(&b, N/2));        // Exactly half
    
    println!("✅ Opposite phases correctly identified");
}

#[test]
fn test_spin_ratio_symmetry() {
    let a = SpinState::new(3, 16, N, M);
    let b = SpinState::new(7, 16, N, M);
    
    let gamma_ab = a.spin_ratio(&b);  // 3 - 7 = -4 → 12 (mod 16)
    let gamma_ba = b.spin_ratio(&a);  // 7 - 3 = 4
    
    // γ(a,b) + γ(b,a) = N (mod N)
    assert_eq!((gamma_ab + gamma_ba) % N, 0);
    
    println!("✅ Spin ratio is antisymmetric (γ(a,b) = -γ(b,a) mod N)");
}

#[test]
fn test_alignment_transitivity() {
    // If a ≈ b and b ≈ c, is a ≈ c?
    // Not necessarily - alignment is NOT transitive in general
    
    let a = SpinState::new(0, 16, N, M);
    let b = SpinState::new(2, 16, N, M);
    let c = SpinState::new(4, 16, N, M);
    
    let threshold = 2;
    
    assert!(a.is_aligned(&b, threshold));  // 0 ≈ 2 ✓
    assert!(b.is_aligned(&c, threshold));  // 2 ≈ 4 ✓
    assert!(!a.is_aligned(&c, threshold)); // 0 ≈ 4 ✗
    
    println!("✅ Alignment is NOT transitive (correct behavior)");
}

#[test]
fn test_alignment_reflexivity() {
    // Every state is aligned with itself
    let a = SpinState::new(7, 12, N, M);
    
    assert!(a.is_aligned(&a, 0));
    assert!(a.is_aligned(&a, 1));
    assert!(a.is_aligned(&a, N));
    
    println!("✅ Alignment is reflexive");
}

#[test]
fn test_amplitude_independent_alignment() {
    // Alignment depends only on phase, not amplitude
    let a = SpinState::new(5, 16, N, M);
    let b = SpinState::new(5, 8, N, M);
    let c = SpinState::new(5, 0, N, M);
    
    assert!(a.is_aligned(&b, 0));
    assert!(a.is_aligned(&c, 0));
    assert!(b.is_aligned(&c, 0));
    
    println!("✅ Alignment is phase-only (amplitude independent)");
}

#[test]
fn test_global_alignment_threshold() {
    // With threshold = N-1, everything aligns
    let a = SpinState::new(0, 16, N, M);
    let b = SpinState::new(8, 16, N, M);  // Maximally different
    
    assert!(a.is_aligned(&b, N - 1));
    
    println!("✅ Maximum threshold aligns all phases");
}
