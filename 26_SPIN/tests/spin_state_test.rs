//! Comprehensive Unit Tests for SpinState
//! 
//! Tests all aspects of the fundamental spin-state unit including:
//! - Creation and validation
//! - Circular distance calculations
//! - Alignment predicates
//! - Compact encoding
//! - Serialization round-trips

use spin::{SpinState};

// ============================================================================
// SECTION 1: Creation and Validation Tests
// ============================================================================

#[test]
fn test_spin_state_creation_valid() {
    let s = SpinState::new(5, 10, 16, 16);
    assert_eq!(s.phase, 5);
    assert_eq!(s.amplitude, 10);
    assert_eq!(s.n, 16);
    assert_eq!(s.m, 16);
}

#[test]
fn test_spin_state_creation_boundary_values() {
    // Maximum valid phase
    let s1 = SpinState::new(255, 128, 256, 256);
    assert_eq!(s1.phase, 255);
    
    // Zero phase
    let s2 = SpinState::new(0, 0, 256, 256);
    assert_eq!(s2.phase, 0);
    assert_eq!(s2.amplitude, 0);
    
    // Maximum amplitude (equal to m)
    let s3 = SpinState::new(0, 256, 256, 256);
    assert_eq!(s3.amplitude, 256);
}

#[test]
#[should_panic(expected = "Phase")]
fn test_spin_state_creation_invalid_phase() {
    // Phase >= n should panic
    SpinState::new(16, 10, 16, 16);
}

#[test]
#[should_panic(expected = "Amplitude")]
fn test_spin_state_creation_invalid_amplitude() {
    // Amplitude > m should panic
    SpinState::new(5, 17, 16, 16);
}

#[test]
fn test_spin_state_zero() {
    let s = SpinState::zero(16, 16);
    assert_eq!(s.phase, 0);
    assert_eq!(s.amplitude, 0);
    assert!(s.is_null());
}

#[test]
fn test_spin_state_unit() {
    let s = SpinState::unit(16, 16);
    assert_eq!(s.phase, 0);
    assert_eq!(s.amplitude, 16);
    assert!(s.is_unit());
}

#[test]
fn test_spin_state_default() {
    let s = SpinState::default();
    assert_eq!(s.n, 16);
    assert_eq!(s.m, 16);
    assert!(s.is_null());
}

// ============================================================================
// SECTION 2: Spin Ratio and Distance Tests
// ============================================================================

#[test]
fn test_spin_ratio_simple() {
    let a = SpinState::new(5, 16, 16, 16);
    let b = SpinState::new(3, 16, 16, 16);
    assert_eq!(a.spin_ratio(&b), 2);
    assert_eq!(b.spin_ratio(&a), 14); // Wrap around
}

#[test]
fn test_spin_ratio_wraparound() {
    let a = SpinState::new(2, 16, 16, 16);
    let b = SpinState::new(14, 16, 16, 16);
    // Distance from 2 to 14 going forward: (2 + 16 - 14) % 16 = 4
    assert_eq!(a.spin_ratio(&b), 4);
    // Distance from 14 to 2 going forward: (14 + 16 - 2) % 16 = 12
    assert_eq!(b.spin_ratio(&a), 12);
}

#[test]
fn test_spin_ratio_same_phase() {
    let a = SpinState::new(7, 16, 16, 16);
    let b = SpinState::new(7, 8, 16, 16);
    assert_eq!(a.spin_ratio(&b), 0);
}

#[test]
fn test_spin_ratio_opposite_phases() {
    let a = SpinState::new(0, 16, 16, 16);
    let b = SpinState::new(8, 16, 16, 16);
    assert_eq!(a.spin_ratio(&b), 8);
    assert_eq!(b.spin_ratio(&a), 8);
}

#[test]
#[should_panic(expected = "same phase resolution")]
fn test_spin_ratio_mismatched_resolution() {
    let a = SpinState::new(5, 16, 16, 16);
    let b = SpinState::new(5, 128, 256, 256);
    a.spin_ratio(&b);
}

// ============================================================================
// SECTION 3: Alignment Predicate Tests
// ============================================================================

#[test]
fn test_alignment_within_tolerance() {
    let a = SpinState::new(0, 16, 16, 16);
    let b = SpinState::new(1, 16, 16, 16);
    assert!(a.is_aligned(&b, 1));
    assert!(a.is_aligned(&b, 2));
}

#[test]
fn test_alignment_outside_tolerance() {
    let a = SpinState::new(0, 16, 16, 16);
    let b = SpinState::new(8, 16, 16, 16);
    assert!(!a.is_aligned(&b, 1));
    assert!(!a.is_aligned(&b, 7));
    assert!(a.is_aligned(&b, 8)); // At exact boundary
}

#[test]
fn test_alignment_wraparound() {
    let a = SpinState::new(0, 16, 16, 16);
    let b = SpinState::new(15, 16, 16, 16); // 1 step away (wrapping)
    assert!(a.is_aligned(&b, 1));
}

#[test]
fn test_alignment_symmetric() {
    let a = SpinState::new(3, 16, 16, 16);
    let b = SpinState::new(5, 16, 16, 16);
    // Both should agree on alignment
    assert!(a.is_aligned(&b, 2));
    assert!(b.is_aligned(&a, 2));
}

// ============================================================================
// SECTION 4: Compact Encoding Tests
// ============================================================================

#[test]
fn test_compact_256_roundtrip() {
    let original = SpinState::new(42, 128, 256, 256);
    let encoded = original.to_compact_256();
    let decoded = SpinState::from_compact_256(encoded);
    assert_eq!(original, decoded);
}

#[test]
fn test_compact_256_boundary_values() {
    // Min values
    let s1 = SpinState::new(0, 0, 256, 256);
    let encoded1 = s1.to_compact_256();
    assert_eq!(SpinState::from_compact_256(encoded1), s1);
    
    // Max values
    let s2 = SpinState::new(255, 255, 256, 256);
    let encoded2 = s2.to_compact_256();
    assert_eq!(SpinState::from_compact_256(encoded2), s2);
}

#[test]
fn test_compact_256_encoding_format() {
    let s = SpinState::new(0xAB, 0xCD, 256, 256);
    let encoded = s.to_compact_256();
    // Bits 15-8: phase (0xAB), Bits 7-0: amplitude (0xCD)
    assert_eq!(encoded, 0xABCD);
}

// ============================================================================
// SECTION 5: Visualization Helpers Tests
// ============================================================================

#[test]
fn test_phase_radians() {
    let s = SpinState::new(0, 16, 16, 16);
    assert!((s.phase_radians() - 0.0).abs() < 1e-10);
    
    let s2 = SpinState::new(8, 16, 16, 16);
    assert!((s2.phase_radians() - std::f64::consts::PI).abs() < 1e-10);
}

#[test]
fn test_amplitude_normalized() {
    let s1 = SpinState::new(0, 0, 16, 16);
    assert!((s1.amplitude_normalized() - 0.0).abs() < 1e-10);
    
    let s2 = SpinState::new(0, 16, 16, 16);
    assert!((s2.amplitude_normalized() - 1.0).abs() < 1e-10);
    
    let s3 = SpinState::new(0, 8, 16, 16);
    assert!((s3.amplitude_normalized() - 0.5).abs() < 1e-10);
}

// ============================================================================
// SECTION 6: Serialization Tests (Serde)
// ============================================================================

#[test]
fn test_serde_json_roundtrip() {
    let original = SpinState::new(42, 128, 256, 256);
    let json = serde_json::to_string(&original).expect("serialize");
    let decoded: SpinState = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(original, decoded);
}

#[test]
fn test_serde_json_format() {
    let s = SpinState::new(10, 20, 256, 256);
    let json = serde_json::to_string(&s).expect("serialize");
    assert!(json.contains("\"phase\":10"));
    assert!(json.contains("\"amplitude\":20"));
}

// ============================================================================
// SECTION 7: Hash and Equality Tests
// ============================================================================

#[test]
fn test_spin_state_equality() {
    let a = SpinState::new(5, 10, 16, 16);
    let b = SpinState::new(5, 10, 16, 16);
    let c = SpinState::new(5, 11, 16, 16);
    
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn test_spin_state_hash_consistency() {
    use std::collections::HashSet;
    
    let mut set = HashSet::new();
    let s1 = SpinState::new(5, 10, 16, 16);
    let s2 = SpinState::new(5, 10, 16, 16);
    
    set.insert(s1);
    assert!(set.contains(&s2));
}

// ============================================================================
// SECTION 8: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_spin_ratio_ops() {
    let a = SpinState::new(42, 128, 256, 256);
    let b = SpinState::new(100, 200, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..1_000_000 {
        std::hint::black_box(a.spin_ratio(&b));
    }
    let elapsed = start.elapsed();
    
    println!("1M spin_ratio ops: {:?}", elapsed);
    println!("Ops/sec: {:.2}M", 1_000_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    // Should complete in reasonable time
    assert!(elapsed.as_millis() < 500, "Performance regression detected");
}

#[test]
fn benchmark_alignment_check() {
    let a = SpinState::new(42, 128, 256, 256);
    let b = SpinState::new(44, 200, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..1_000_000 {
        std::hint::black_box(a.is_aligned(&b, 5));
    }
    let elapsed = start.elapsed();
    
    println!("1M alignment checks: {:?}", elapsed);
    assert!(elapsed.as_millis() < 500, "Performance regression detected");
}
