//! Comprehensive Unit Tests for SpinCell
//! 
//! Tests all aspects of the atomic execution unit including:
//! - Cell creation and configuration
//! - Neighbor management
//! - Alignment predicates
//! - Builder pattern methods

use spin::{SpinState, SpinCell};

// ============================================================================
// SECTION 1: Creation Tests
// ============================================================================

#[test]
fn test_cell_creation_basic() {
    let state = SpinState::new(5, 16, 16, 16);
    let cell = SpinCell::new(42, state);
    
    assert_eq!(cell.id, 42);
    assert_eq!(cell.state.phase, 5);
    assert_eq!(cell.state.amplitude, 16);
    assert!(cell.neighbors.is_empty());
    assert_eq!(cell.alignment_threshold, 1);
    assert!((cell.evolution_rate - 1.0).abs() < 1e-10);
    assert!((cell.coupling_strength - 1.0).abs() < 1e-10);
}

#[test]
fn test_cell_with_neighbors() {
    let state = SpinState::unit(16, 16);
    let cell = SpinCell::with_neighbors(100, state, vec![0, 1, 2, 3]);
    
    assert_eq!(cell.id, 100);
    assert_eq!(cell.neighbors.len(), 4);
    assert!(cell.neighbors.contains(&0));
    assert!(cell.neighbors.contains(&3));
}

#[test]
fn test_cell_with_empty_neighbors() {
    let state = SpinState::zero(16, 16);
    let cell = SpinCell::with_neighbors(0, state, vec![]);
    
    assert!(cell.neighbors.is_empty());
}

// ============================================================================
// SECTION 2: Builder Pattern Tests
// ============================================================================

#[test]
fn test_with_threshold() {
    let state = SpinState::new(5, 16, 16, 16);
    let cell = SpinCell::new(0, state).with_threshold(5);
    
    assert_eq!(cell.alignment_threshold, 5);
}

#[test]
fn test_with_evolution_params() {
    let state = SpinState::new(5, 16, 16, 16);
    let cell = SpinCell::new(0, state).with_evolution_params(0.5, 2.0);
    
    assert!((cell.evolution_rate - 0.5).abs() < 1e-10);
    assert!((cell.coupling_strength - 2.0).abs() < 1e-10);
}

#[test]
fn test_builder_chaining() {
    let state = SpinState::new(10, 100, 256, 256);
    let cell = SpinCell::new(42, state)
        .with_threshold(10)
        .with_evolution_params(0.75, 1.5);
    
    assert_eq!(cell.id, 42);
    assert_eq!(cell.alignment_threshold, 10);
    assert!((cell.evolution_rate - 0.75).abs() < 1e-10);
    assert!((cell.coupling_strength - 1.5).abs() < 1e-10);
}

// ============================================================================
// SECTION 3: Neighbor Management Tests
// ============================================================================

#[test]
fn test_add_neighbor() {
    let state = SpinState::unit(16, 16);
    let mut cell = SpinCell::new(0, state);
    
    cell.add_neighbor(1);
    cell.add_neighbor(2);
    cell.add_neighbor(3);
    
    assert_eq!(cell.neighbors.len(), 3);
    assert!(cell.neighbors.contains(&1));
    assert!(cell.neighbors.contains(&2));
    assert!(cell.neighbors.contains(&3));
}

#[test]
fn test_add_neighbor_no_duplicates() {
    let state = SpinState::unit(16, 16);
    let mut cell = SpinCell::new(0, state);
    
    cell.add_neighbor(1);
    cell.add_neighbor(1); // Duplicate
    cell.add_neighbor(1); // Duplicate
    
    assert_eq!(cell.neighbors.len(), 1);
}

#[test]
fn test_add_many_neighbors() {
    let state = SpinState::unit(256, 256);
    let mut cell = SpinCell::new(0, state);
    
    for i in 1..100 {
        cell.add_neighbor(i);
    }
    
    assert_eq!(cell.neighbors.len(), 99);
}

// ============================================================================
// SECTION 4: Alignment Tests
// ============================================================================

#[test]
fn test_is_aligned_with_aligned_state() {
    let cell_state = SpinState::new(5, 16, 16, 16);
    let cell = SpinCell::new(0, cell_state).with_threshold(2);
    
    let other = SpinState::new(6, 16, 16, 16); // 1 step away
    assert!(cell.is_aligned_with(&other));
    
    let other2 = SpinState::new(7, 16, 16, 16); // 2 steps away
    assert!(cell.is_aligned_with(&other2));
}

#[test]
fn test_is_aligned_with_unaligned_state() {
    let cell_state = SpinState::new(0, 16, 16, 16);
    let cell = SpinCell::new(0, cell_state).with_threshold(2);
    
    let other = SpinState::new(8, 16, 16, 16); // 8 steps away
    assert!(!cell.is_aligned_with(&other));
}

#[test]
fn test_is_aligned_with_wraparound() {
    let cell_state = SpinState::new(0, 16, 16, 16);
    let cell = SpinCell::new(0, cell_state).with_threshold(2);
    
    let other = SpinState::new(15, 16, 16, 16); // 1 step away (wrap)
    assert!(cell.is_aligned_with(&other));
}

// ============================================================================
// SECTION 5: Halt Detection Tests
// ============================================================================

#[test]
fn test_is_halted_null_state() {
    let state = SpinState::zero(16, 16);
    let cell = SpinCell::new(0, state);
    
    assert!(cell.is_halted());
}

#[test]
fn test_is_halted_active_state() {
    let state = SpinState::unit(16, 16);
    let cell = SpinCell::new(0, state);
    
    assert!(!cell.is_halted());
}

#[test]
fn test_is_halted_partial_amplitude() {
    let state = SpinState::new(5, 1, 16, 16);
    let cell = SpinCell::new(0, state);
    
    assert!(!cell.is_halted()); // Any amplitude > 0 means active
}

// ============================================================================
// SECTION 6: Clone Tests
// ============================================================================

#[test]
fn test_cell_clone() {
    let state = SpinState::new(10, 100, 256, 256);
    let cell = SpinCell::with_neighbors(42, state, vec![1, 2, 3])
        .with_threshold(5)
        .with_evolution_params(0.5, 2.0);
    
    let cloned = cell.clone();
    
    assert_eq!(cloned.id, cell.id);
    assert_eq!(cloned.state, cell.state);
    assert_eq!(cloned.neighbors, cell.neighbors);
    assert_eq!(cloned.alignment_threshold, cell.alignment_threshold);
    assert!((cloned.evolution_rate - cell.evolution_rate).abs() < 1e-10);
    assert!((cloned.coupling_strength - cell.coupling_strength).abs() < 1e-10);
}

// ============================================================================
// SECTION 7: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_cell_creation() {
    let start = std::time::Instant::now();
    
    for i in 0..100_000 {
        let state = SpinState::new((i % 256) as u16, 128, 256, 256);
        std::hint::black_box(SpinCell::new(i as u64, state));
    }
    
    let elapsed = start.elapsed();
    println!("100K cell creations: {:?}", elapsed);
    println!("Cells/sec: {:.2}M", 100_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression detected");
}

#[test]
fn benchmark_alignment_check() {
    let cell_state = SpinState::new(128, 200, 256, 256);
    let cell = SpinCell::new(0, cell_state).with_threshold(10);
    let other = SpinState::new(130, 200, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..1_000_000 {
        std::hint::black_box(cell.is_aligned_with(&other));
    }
    let elapsed = start.elapsed();
    
    println!("1M cell alignment checks: {:?}", elapsed);
    assert!(elapsed.as_millis() < 500, "Performance regression detected");
}
