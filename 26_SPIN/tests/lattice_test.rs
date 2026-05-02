//! Comprehensive Unit Tests for SpinLattice
//! 
//! Tests all aspects of the lattice structure including:
//! - Construction and modification
//! - Cell management
//! - Topology creation (chain, ring, fully-connected)
//! - Fixed point detection

use spin::{SpinState, SpinLattice};

// ============================================================================
// SECTION 1: Construction Tests
// ============================================================================

#[test]
fn test_lattice_new() {
    let lattice = SpinLattice::new();
    assert!(lattice.is_empty());
    assert_eq!(lattice.len(), 0);
}

#[test]
fn test_lattice_with_capacity() {
    let lattice = SpinLattice::with_capacity(100);
    assert!(lattice.is_empty());
    // Capacity doesn't change len, just pre-allocates
}

#[test]
fn test_lattice_default() {
    let lattice = SpinLattice::default();
    assert!(lattice.is_empty());
}

// ============================================================================
// SECTION 2: Cell Management Tests
// ============================================================================

#[test]
fn test_add_cell() {
    let mut lattice = SpinLattice::new();
    let idx = lattice.add_cell(SpinState::unit(16, 16));
    
    assert_eq!(idx, 0);
    assert_eq!(lattice.len(), 1);
    
    let idx2 = lattice.add_cell(SpinState::new(5, 10, 16, 16));
    assert_eq!(idx2, 1);
    assert_eq!(lattice.len(), 2);
}

#[test]
fn test_add_cell_with_neighbors() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::unit(16, 16)); // idx 0
    lattice.add_cell(SpinState::unit(16, 16)); // idx 1
    
    let idx = lattice.add_cell_with_neighbors(SpinState::unit(16, 16), vec![0, 1]);
    
    assert_eq!(idx, 2);
    assert!(lattice.cells[2].neighbors.contains(&0));
    assert!(lattice.cells[2].neighbors.contains(&1));
}

#[test]
fn test_get_set_state() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(5, 10, 16, 16));
    
    let state = lattice.get_state(0);
    assert_eq!(state.phase, 5);
    assert_eq!(state.amplitude, 10);
    
    lattice.set_state(0, SpinState::new(10, 15, 16, 16));
    let new_state = lattice.get_state(0);
    assert_eq!(new_state.phase, 10);
    assert_eq!(new_state.amplitude, 15);
}

// ============================================================================
// SECTION 3: Connection Tests
// ============================================================================

#[test]
fn test_connect_bidirectional() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::unit(16, 16));
    let b = lattice.add_cell(SpinState::unit(16, 16));
    
    lattice.connect(a, b);
    
    assert!(lattice.cells[a].neighbors.contains(&b));
    assert!(lattice.cells[b].neighbors.contains(&a));
}

#[test]
fn test_connect_directed() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::unit(16, 16));
    let b = lattice.add_cell(SpinState::unit(16, 16));
    
    lattice.connect_directed(a, b);
    
    assert!(lattice.cells[a].neighbors.contains(&b));
    assert!(!lattice.cells[b].neighbors.contains(&a));
}

#[test]
fn test_connect_multiple() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::unit(16, 16));
    let b = lattice.add_cell(SpinState::unit(16, 16));
    let c = lattice.add_cell(SpinState::unit(16, 16));
    
    lattice.connect(a, b);
    lattice.connect(a, c);
    lattice.connect(b, c);
    
    assert_eq!(lattice.cells[a].neighbors.len(), 2);
    assert_eq!(lattice.cells[b].neighbors.len(), 2);
    assert_eq!(lattice.cells[c].neighbors.len(), 2);
}

// ============================================================================
// SECTION 4: Topology Factory Tests
// ============================================================================

#[test]
fn test_create_chain() {
    let lattice = SpinLattice::create_chain(16, 16, 5);
    
    assert_eq!(lattice.len(), 5);
    
    // First cell connected to second only
    assert_eq!(lattice.cells[0].neighbors, vec![1]);
    
    // Middle cells connected to both neighbors
    assert!(lattice.cells[2].neighbors.contains(&1));
    assert!(lattice.cells[2].neighbors.contains(&3));
    
    // Last cell connected to second-to-last only
    assert_eq!(lattice.cells[4].neighbors, vec![3]);
}

#[test]
fn test_create_chain_single() {
    let lattice = SpinLattice::create_chain(16, 16, 1);
    
    assert_eq!(lattice.len(), 1);
    assert!(lattice.cells[0].neighbors.is_empty());
}

#[test]
fn test_create_ring() {
    let lattice = SpinLattice::create_ring(16, 16, 4);
    
    assert_eq!(lattice.len(), 4);
    
    // Ring closure: first connected to last
    assert!(lattice.cells[0].neighbors.contains(&3));
    assert!(lattice.cells[3].neighbors.contains(&0));
    
    // All cells have exactly 2 neighbors
    for cell in &lattice.cells {
        assert_eq!(cell.neighbors.len(), 2);
    }
}

#[test]
fn test_create_ring_two_cells() {
    let lattice = SpinLattice::create_ring(16, 16, 2);
    
    assert_eq!(lattice.len(), 2);
    // Both connected to each other
    assert!(lattice.cells[0].neighbors.contains(&1));
    assert!(lattice.cells[1].neighbors.contains(&0));
}

#[test]
fn test_create_fully_connected() {
    let lattice = SpinLattice::create_fully_connected(16, 16, 4);
    
    assert_eq!(lattice.len(), 4);
    
    // Each cell connected to all others
    for i in 0..4 {
        assert_eq!(lattice.cells[i].neighbors.len(), 3);
        for j in 0..4 {
            if i != j {
                assert!(lattice.cells[i].neighbors.contains(&j));
            }
        }
    }
}

#[test]
fn test_create_fully_connected_large() {
    let lattice = SpinLattice::create_fully_connected(256, 256, 10);
    
    assert_eq!(lattice.len(), 10);
    // Each cell should have n-1 = 9 neighbors
    for cell in &lattice.cells {
        assert_eq!(cell.neighbors.len(), 9);
    }
}

// ============================================================================
// SECTION 5: Fixed Point Detection Tests
// ============================================================================

#[test]
fn test_is_fixed_point_empty() {
    let lattice = SpinLattice::new();
    assert!(lattice.is_fixed_point());
}

#[test]
fn test_is_fixed_point_all_same() {
    let mut lattice = SpinLattice::new();
    let state = SpinState::new(5, 10, 16, 16);
    
    for _ in 0..5 {
        lattice.add_cell(state);
    }
    
    assert!(lattice.is_fixed_point());
}

#[test]
fn test_is_fixed_point_all_null() {
    let mut lattice = SpinLattice::new();
    
    for _ in 0..5 {
        lattice.add_cell(SpinState::zero(16, 16));
    }
    
    assert!(lattice.is_fixed_point());
}

#[test]
fn test_is_fixed_point_mixed_with_null() {
    let mut lattice = SpinLattice::new();
    let state = SpinState::new(5, 10, 16, 16);
    
    lattice.add_cell(state);
    lattice.add_cell(SpinState::zero(16, 16));
    lattice.add_cell(state);
    
    assert!(lattice.is_fixed_point()); // Same or null
}

#[test]
fn test_is_fixed_point_different_states() {
    let mut lattice = SpinLattice::new();
    
    lattice.add_cell(SpinState::new(5, 10, 16, 16));
    lattice.add_cell(SpinState::new(10, 10, 16, 16));
    
    assert!(!lattice.is_fixed_point());
}

// ============================================================================
// SECTION 6: Halted Cell Detection Tests
// ============================================================================

#[test]
fn test_has_halted_cell_none() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::unit(16, 16));
    lattice.add_cell(SpinState::unit(16, 16));
    
    assert!(!lattice.has_halted_cell());
}

#[test]
fn test_has_halted_cell_some() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::unit(16, 16));
    lattice.add_cell(SpinState::zero(16, 16)); // Halted
    
    assert!(lattice.has_halted_cell());
}

#[test]
fn test_has_halted_cell_all() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::zero(16, 16));
    lattice.add_cell(SpinState::zero(16, 16));
    
    assert!(lattice.has_halted_cell());
}

// ============================================================================
// SECTION 7: Visualization Helper Tests
// ============================================================================

#[test]
fn test_phases() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(5, 10, 16, 16));
    lattice.add_cell(SpinState::new(10, 10, 16, 16));
    lattice.add_cell(SpinState::new(15, 10, 16, 16));
    
    let phases = lattice.phases();
    assert_eq!(phases, vec![5, 10, 15]);
}

#[test]
fn test_amplitudes() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(5, 10, 16, 16));
    lattice.add_cell(SpinState::new(10, 12, 16, 16));
    lattice.add_cell(SpinState::new(15, 14, 16, 16));
    
    let amplitudes = lattice.amplitudes();
    assert_eq!(amplitudes, vec![10, 12, 14]);
}

// ============================================================================
// SECTION 8: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_lattice_construction() {
    let start = std::time::Instant::now();
    
    let mut lattice = SpinLattice::with_capacity(10_000);
    for i in 0..10_000 {
        lattice.add_cell(SpinState::new((i % 256) as u16, 128, 256, 256));
    }
    
    let elapsed = start.elapsed();
    println!("10K cell lattice construction: {:?}", elapsed);
    println!("Cells/sec: {:.2}M", 10_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression detected");
}

#[test]
fn benchmark_fully_connected_construction() {
    let start = std::time::Instant::now();
    
    let lattice = SpinLattice::create_fully_connected(256, 256, 100);
    
    let elapsed = start.elapsed();
    println!("100-node fully connected lattice: {:?}", elapsed);
    
    // Verify connectivity
    assert_eq!(lattice.len(), 100);
    assert_eq!(lattice.cells[0].neighbors.len(), 99);
    
    assert!(elapsed.as_millis() < 100, "Performance regression detected");
}

#[test]
fn benchmark_ring_lattice_large() {
    let start = std::time::Instant::now();
    
    let lattice = SpinLattice::create_ring(256, 256, 100_000);
    
    let elapsed = start.elapsed();
    println!("100K ring lattice creation: {:?}", elapsed);
    
    assert_eq!(lattice.len(), 100_000);
    assert!(elapsed.as_millis() < 1000, "Performance regression detected");
}

#[test]
fn benchmark_phase_extraction() {
    let lattice = SpinLattice::create_ring(256, 256, 10_000);
    
    let start = std::time::Instant::now();
    for _ in 0..100 {
        std::hint::black_box(lattice.phases());
    }
    let elapsed = start.elapsed();
    
    println!("100x phase extraction from 10K lattice: {:?}", elapsed);
    assert!(elapsed.as_millis() < 200, "Performance regression detected");
}
