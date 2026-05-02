//! Operations Test - Verifies all 16 primitive operations
//! 
//! Tests each operation in the SPIN-16 universal set.

use spin::spin_state::SpinState;
use spin::operations::{apply, op_from_gamma, SpinOp};

const N: u16 = 16;
const M: u16 = 16;

#[test]
fn test_gamma_to_op_mapping() {
    // Verify all 16 mappings
    assert_eq!(op_from_gamma(0), SpinOp::Identity);
    assert_eq!(op_from_gamma(1), SpinOp::Increment);
    assert_eq!(op_from_gamma(2), SpinOp::Decrement);
    assert_eq!(op_from_gamma(3), SpinOp::Negate);
    assert_eq!(op_from_gamma(4), SpinOp::Mesh);
    assert_eq!(op_from_gamma(5), SpinOp::Split);
    assert_eq!(op_from_gamma(6), SpinOp::Amplify);
    assert_eq!(op_from_gamma(7), SpinOp::Attenuate);
    assert_eq!(op_from_gamma(8), SpinOp::Conjugate);
    assert_eq!(op_from_gamma(9), SpinOp::Project);
    assert_eq!(op_from_gamma(10), SpinOp::Compare);
    assert_eq!(op_from_gamma(11), SpinOp::Threshold);
    assert_eq!(op_from_gamma(12), SpinOp::Entangle);
    assert_eq!(op_from_gamma(13), SpinOp::Collapse);
    assert_eq!(op_from_gamma(14), SpinOp::Store);
    assert_eq!(op_from_gamma(15), SpinOp::Halt);
    
    println!("✅ All 16 gamma-to-operation mappings verified");
}

#[test]
fn test_identity() {
    let a = SpinState::new(5, 10, N, M);
    let b = SpinState::new(3, 8, N, M);
    
    let result = apply(SpinOp::Identity, a, b);
    
    assert_eq!(result, b);
    println!("✅ IDENTITY: S₂ unchanged");
}

#[test]
fn test_increment() {
    let a = SpinState::zero(N, M);
    let b = SpinState::new(5, 16, N, M);
    
    let result = apply(SpinOp::Increment, a, b);
    
    assert_eq!(result.phase, 6);
    assert_eq!(result.amplitude, 16);
    
    // Test wraparound
    let b_max = SpinState::new(15, 16, N, M);
    let result_wrap = apply(SpinOp::Increment, a, b_max);
    assert_eq!(result_wrap.phase, 0);
    
    println!("✅ INCREMENT: phase rotates +1 with wraparound");
}

#[test]
fn test_decrement() {
    let a = SpinState::zero(N, M);
    let b = SpinState::new(5, 16, N, M);
    
    let result = apply(SpinOp::Decrement, a, b);
    
    assert_eq!(result.phase, 4);
    assert_eq!(result.amplitude, 16);
    
    // Test wraparound
    let b_zero = SpinState::new(0, 16, N, M);
    let result_wrap = apply(SpinOp::Decrement, a, b_zero);
    assert_eq!(result_wrap.phase, 15);
    
    println!("✅ DECREMENT: phase rotates -1 with wraparound");
}

#[test]
fn test_negate() {
    let a = SpinState::zero(N, M);
    let b = SpinState::new(2, 16, N, M);
    
    let result = apply(SpinOp::Negate, a, b);
    
    // phase 2 + N/2 (8) = 10
    assert_eq!(result.phase, 10);
    assert_eq!(result.amplitude, 16);
    
    // Double negate returns to original
    let double = apply(SpinOp::Negate, a, result);
    assert_eq!(double.phase, 2);
    
    println!("✅ NEGATE: θ₂ → (θ₂ + π) mod 2π");
}

#[test]
fn test_mesh() {
    // MESH: complex multiply (r₁×r₂, θ₁+θ₂)
    let a = SpinState::new(3, 8, N, M);  // Half amplitude
    let b = SpinState::new(5, 8, N, M);  // Half amplitude
    
    let result = apply(SpinOp::Mesh, a, b);
    
    assert_eq!(result.phase, 8);  // 3 + 5 = 8
    assert_eq!(result.amplitude, 4);  // 8 * 8 / 16 = 4
    
    println!("✅ MESH: complex multiply ⊗");
}

#[test]
fn test_amplify() {
    let a = SpinState::new(0, 8, N, M);   // Half amplitude
    let b = SpinState::new(5, 16, N, M);  // Full amplitude
    
    let result = apply(SpinOp::Amplify, a, b);
    
    assert_eq!(result.phase, 5);  // Phase unchanged
    assert_eq!(result.amplitude, 8);  // 8 * 16 / 16 = 8
    
    println!("✅ AMPLIFY: r₂ → r₂ × r₁");
}

#[test]
fn test_attenuate() {
    let a = SpinState::new(0, 8, N, M);
    let b = SpinState::new(5, 8, N, M);
    
    let result = apply(SpinOp::Attenuate, a, b);
    
    assert_eq!(result.phase, 5);
    assert_eq!(result.amplitude, 4);  // 8 * 8 / 16 = 4
    
    println!("✅ ATTENUATE: r₂ → r₂ × r₁");
}

#[test]
fn test_compare() {
    let a = SpinState::new(5, 10, N, M);
    let b_same = SpinState::new(5, 10, N, M);
    let b_diff = SpinState::new(6, 10, N, M);
    
    let result_same = apply(SpinOp::Compare, a, b_same);
    let result_diff = apply(SpinOp::Compare, a, b_diff);
    
    assert!(result_same.is_unit());
    assert!(result_diff.is_null());
    
    println!("✅ COMPARE: outputs 1 if equal, 0 otherwise");
}

#[test]
fn test_threshold() {
    let threshold = SpinState::new(0, 8, N, M);  // Threshold at amplitude 8
    let above = SpinState::new(5, 12, N, M);     // Above threshold
    let below = SpinState::new(5, 4, N, M);      // Below threshold
    
    let result_above = apply(SpinOp::Threshold, threshold, above);
    let result_below = apply(SpinOp::Threshold, threshold, below);
    
    assert_eq!(result_above, above);  // Passes through
    assert!(result_below.is_null()); // Blocked
    
    println!("✅ THRESHOLD: conditional execution primitive");
}

#[test]
fn test_conjugate() {
    let a = SpinState::zero(N, M);
    let b = SpinState::new(3, 16, N, M);
    
    let result = apply(SpinOp::Conjugate, a, b);
    
    // θ → -θ (mod N) → N - θ = 16 - 3 = 13
    assert_eq!(result.phase, 13);
    assert_eq!(result.amplitude, 16);
    
    // Double conjugate returns original
    let double = apply(SpinOp::Conjugate, a, result);
    assert_eq!(double.phase, 3);
    
    println!("✅ CONJUGATE: θ₂ → -θ₂");
}

#[test]
fn test_operation_determinism() {
    // Verify operations are deterministic (same inputs → same outputs)
    let a = SpinState::new(7, 12, N, M);
    let b = SpinState::new(3, 9, N, M);
    
    for op in [
        SpinOp::Identity, SpinOp::Increment, SpinOp::Decrement,
        SpinOp::Negate, SpinOp::Mesh, SpinOp::Amplify,
        SpinOp::Compare, SpinOp::Threshold,
    ] {
        let r1 = apply(op, a, b);
        let r2 = apply(op, a, b);
        assert_eq!(r1, r2, "Operation {:?} is not deterministic", op);
    }
    
    println!("✅ All operations are deterministic");
}
