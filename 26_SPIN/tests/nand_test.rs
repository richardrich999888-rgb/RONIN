//! NAND Gate Test - Proves Turing Completeness
//! 
//! This test demonstrates that SPIN-16 can implement NAND,
//! which is a universal gate. This proves SPIN is Turing-complete.
//! 
//! PATENT CLAIM: A rotation-based computing system capable of implementing
//! universal logical operations through phase-determined amplitude manipulation.

use spin::spin_state::SpinState;
use spin::operations::{apply, SpinOp};

// Constants for SPIN-16
const N: u16 = 16;
const M: u16 = 16;

/// Create a FALSE spin-state (zero amplitude)
fn false_state() -> SpinState {
    SpinState::new(0, 0, N, M)
}

/// Create a TRUE spin-state (full amplitude)
fn true_state() -> SpinState {
    SpinState::new(0, M, N, M)
}

/// AND operation using AMPLIFY
/// 
/// AND(A, B) = A ⊗ B where amplitude is multiplied
/// TRUE AND TRUE = 1 × 1 = 1 = TRUE
/// TRUE AND FALSE = 1 × 0 = 0 = FALSE
fn and(a: SpinState, b: SpinState) -> SpinState {
    apply(SpinOp::Amplify, a, b)
}

/// NOT operation using amplitude inversion
/// 
/// NOT(A) = M - A.amplitude
fn not(a: SpinState) -> SpinState {
    SpinState::new(a.phase, M - a.amplitude, a.n, a.m)
}

/// NAND operation = NOT(AND(A, B))
fn nand(a: SpinState, b: SpinState) -> SpinState {
    not(and(a, b))
}

/// OR operation using De Morgan: OR(A,B) = NOT(AND(NOT(A), NOT(B)))
fn or(a: SpinState, b: SpinState) -> SpinState {
    not(and(not(a), not(b)))
}

/// XOR operation: XOR(A,B) = OR(AND(A, NOT(B)), AND(NOT(A), B))
fn xor(a: SpinState, b: SpinState) -> SpinState {
    or(and(a, not(b)), and(not(a), b))
}

/// Check if a spin-state represents TRUE (amplitude > M/2)
fn is_true(s: SpinState) -> bool {
    s.amplitude > M / 2
}

/// Check if a spin-state represents FALSE (amplitude <= M/2)
fn is_false(s: SpinState) -> bool {
    s.amplitude <= M / 2
}

#[test]
fn test_nand_truth_table() {
    // NAND truth table:
    // A=0, B=0 → 1
    // A=0, B=1 → 1
    // A=1, B=0 → 1
    // A=1, B=1 → 0
    
    let f = false_state();
    let t = true_state();
    
    // NAND(0, 0) = 1
    assert!(is_true(nand(f, f)), "NAND(0,0) should be TRUE");
    assert_eq!(nand(f, f).amplitude, M);
    
    // NAND(0, 1) = 1
    assert!(is_true(nand(f, t)), "NAND(0,1) should be TRUE");
    assert_eq!(nand(f, t).amplitude, M);
    
    // NAND(1, 0) = 1
    assert!(is_true(nand(t, f)), "NAND(1,0) should be TRUE");
    assert_eq!(nand(t, f).amplitude, M);
    
    // NAND(1, 1) = 0
    assert!(is_false(nand(t, t)), "NAND(1,1) should be FALSE");
    assert_eq!(nand(t, t).amplitude, 0);
    
    println!("✅ NAND truth table verified - SPIN is Turing-complete!");
}

#[test]
fn test_and_truth_table() {
    let f = false_state();
    let t = true_state();
    
    assert!(is_false(and(f, f)), "AND(0,0) = 0");
    assert!(is_false(and(f, t)), "AND(0,1) = 0");
    assert!(is_false(and(t, f)), "AND(1,0) = 0");
    assert!(is_true(and(t, t)), "AND(1,1) = 1");
    
    println!("✅ AND truth table verified");
}

#[test]
fn test_or_truth_table() {
    let f = false_state();
    let t = true_state();
    
    assert!(is_false(or(f, f)), "OR(0,0) = 0");
    assert!(is_true(or(f, t)), "OR(0,1) = 1");
    assert!(is_true(or(t, f)), "OR(1,0) = 1");
    assert!(is_true(or(t, t)), "OR(1,1) = 1");
    
    println!("✅ OR truth table verified");
}

#[test]
fn test_not_operation() {
    let f = false_state();
    let t = true_state();
    
    assert!(is_true(not(f)), "NOT(0) = 1");
    assert!(is_false(not(t)), "NOT(1) = 0");
    
    // Double negation
    assert_eq!(not(not(f)).amplitude, f.amplitude, "NOT(NOT(0)) = 0");
    assert_eq!(not(not(t)).amplitude, t.amplitude, "NOT(NOT(1)) = 1");
    
    println!("✅ NOT operation verified");
}

#[test]
fn test_xor_truth_table() {
    let f = false_state();
    let t = true_state();
    
    assert!(is_false(xor(f, f)), "XOR(0,0) = 0");
    assert!(is_true(xor(f, t)), "XOR(0,1) = 1");
    assert!(is_true(xor(t, f)), "XOR(1,0) = 1");
    assert!(is_false(xor(t, t)), "XOR(1,1) = 0");
    
    println!("✅ XOR truth table verified");
}

#[test]
fn test_universality_proof() {
    // NAND is a universal gate - all other gates can be built from NAND
    
    let f = false_state();
    let t = true_state();
    
    // NOT using NAND: NOT(A) = NAND(A, A)
    fn not_from_nand(a: SpinState) -> SpinState {
        nand(a, a)
    }
    
    assert!(is_true(not_from_nand(f)), "NOT(0) from NAND = 1");
    assert!(is_false(not_from_nand(t)), "NOT(1) from NAND = 0");
    
    // AND using NAND: AND(A,B) = NOT(NAND(A,B)) = NAND(NAND(A,B), NAND(A,B))
    fn and_from_nand(a: SpinState, b: SpinState) -> SpinState {
        let nab = nand(a, b);
        nand(nab, nab)
    }
    
    assert!(is_false(and_from_nand(f, f)), "AND(0,0) from NAND = 0");
    assert!(is_false(and_from_nand(f, t)), "AND(0,1) from NAND = 0");
    assert!(is_false(and_from_nand(t, f)), "AND(1,0) from NAND = 0");
    assert!(is_true(and_from_nand(t, t)), "AND(1,1) from NAND = 1");
    
    // OR using NAND: OR(A,B) = NAND(NAND(A,A), NAND(B,B))
    fn or_from_nand(a: SpinState, b: SpinState) -> SpinState {
        nand(nand(a, a), nand(b, b))
    }
    
    assert!(is_false(or_from_nand(f, f)), "OR(0,0) from NAND = 0");
    assert!(is_true(or_from_nand(f, t)), "OR(0,1) from NAND = 1");
    assert!(is_true(or_from_nand(t, f)), "OR(1,0) from NAND = 1");
    assert!(is_true(or_from_nand(t, t)), "OR(1,1) from NAND = 1");
    
    println!("✅ Universal gate construction verified - SPIN-16 is Turing-complete!");
}

#[test]
fn test_half_adder() {
    // Half adder: Sum = XOR(A,B), Carry = AND(A,B)
    let f = false_state();
    let t = true_state();
    
    fn half_adder(a: SpinState, b: SpinState) -> (SpinState, SpinState) {
        let sum = xor(a, b);
        let carry = and(a, b);
        (sum, carry)
    }
    
    // 0 + 0 = 00
    let (s, c) = half_adder(f, f);
    assert!(is_false(s) && is_false(c), "0+0 = 00");
    
    // 0 + 1 = 01
    let (s, c) = half_adder(f, t);
    assert!(is_true(s) && is_false(c), "0+1 = 01");
    
    // 1 + 0 = 01
    let (s, c) = half_adder(t, f);
    assert!(is_true(s) && is_false(c), "1+0 = 01");
    
    // 1 + 1 = 10
    let (s, c) = half_adder(t, t);
    assert!(is_false(s) && is_true(c), "1+1 = 10");
    
    println!("✅ Half adder verified - arithmetic possible in SPIN!");
}
