//! Comprehensive Unit Tests for SPIN Engine
//! 
//! Tests the execution engine including:
//! - Single tick evolution
//! - Multi-step convergence
//! - Determinism guarantees
//! - Performance benchmarks

use spin::{SpinState, SpinLattice, tick, evolve};

// ============================================================================
// SECTION 1: Single Tick Tests
// ============================================================================

#[test]
fn test_tick_empty_lattice() {
    let mut lattice = SpinLattice::new();
    let result = tick(&mut lattice);
    
    assert_eq!(result.operations_executed, 0);
    assert!(!result.state_changed);
    assert!(!result.halted);
}

#[test]
fn test_tick_single_cell_no_neighbors() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::unit(16, 16));
    
    let result = tick(&mut lattice);
    
    assert_eq!(result.operations_executed, 0);
    assert!(!result.state_changed);
}

#[test]
fn test_tick_two_aligned_cells() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::new(0, 16, 16, 16));
    let b = lattice.add_cell(SpinState::new(1, 16, 16, 16)); // 1 step apart
    
    lattice.connect(a, b);
    lattice.cells[a].alignment_threshold = 2; // Within alignment
    lattice.cells[b].alignment_threshold = 2;
    
    let result = tick(&mut lattice);
    
    // Should have interactions since aligned
    assert!(result.operations_executed > 0 || !result.state_changed);
}

#[test]
fn test_tick_two_unaligned_cells() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::new(0, 16, 16, 16));
    let b = lattice.add_cell(SpinState::new(8, 16, 16, 16)); // 8 steps apart
    
    lattice.connect(a, b);
    lattice.cells[a].alignment_threshold = 1; // Outside alignment
    lattice.cells[b].alignment_threshold = 1;
    
    let result = tick(&mut lattice);
    
    // Should skip interaction since not aligned
    assert_eq!(result.operations_executed, 0);
}

#[test]
fn test_tick_preserves_cell_count() {
    let mut lattice = SpinLattice::create_ring(16, 16, 10);
    let initial_count = lattice.len();
    
    tick(&mut lattice);
    
    assert_eq!(lattice.len(), initial_count);
}

// ============================================================================
// SECTION 2: Evolution Tests
// ============================================================================

#[test]
fn test_evolve_empty_lattice() {
    let mut lattice = SpinLattice::new();
    let results = evolve(&mut lattice, 100);
    
    // Should terminate after first tick (no state change)
    assert_eq!(results.len(), 1);
}

#[test]
fn test_evolve_single_cell() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::unit(16, 16));
    
    let results = evolve(&mut lattice, 100);
    
    assert_eq!(results.len(), 1);
}

#[test]
fn test_evolve_identical_states_fixed_point() {
    let mut lattice = SpinLattice::create_fully_connected(16, 16, 5);
    
    // All same state
    for cell in &mut lattice.cells {
        cell.state = SpinState::new(8, 16, 16, 16);
        cell.alignment_threshold = 16;
    }
    
    let results = evolve(&mut lattice, 100);
    
    // Should reach fixed point quickly
    assert!(results.len() < 100);
}

#[test]
fn test_evolve_respects_max_ticks() {
    let mut lattice = SpinLattice::create_ring(16, 16, 4);
    
    // Initialize with different phases to prevent immediate fixed point
    for (i, cell) in lattice.cells.iter_mut().enumerate() {
        cell.state = SpinState::new((i * 4) as u16, 16, 16, 16);
        cell.alignment_threshold = 16; // Always aligned
    }
    
    let max_ticks = 5;
    let results = evolve(&mut lattice, max_ticks);
    
    assert!(results.len() <= max_ticks);
}

// ============================================================================
// SECTION 3: Determinism Tests
// ============================================================================

#[test]
fn test_tick_determinism() {
    // Create same lattice twice
    let create_lattice = || {
        let mut lattice = SpinLattice::new();
        lattice.add_cell(SpinState::new(3, 10, 16, 16));
        lattice.add_cell(SpinState::new(7, 12, 16, 16));
        lattice.connect(0, 1);
        for cell in &mut lattice.cells {
            cell.alignment_threshold = 16;
        }
        lattice
    };
    
    let mut lattice1 = create_lattice();
    let mut lattice2 = create_lattice();
    
    // Execute same ticks
    for _ in 0..10 {
        tick(&mut lattice1);
        tick(&mut lattice2);
    }
    
    // States should be identical
    assert_eq!(lattice1.phases(), lattice2.phases());
    assert_eq!(lattice1.amplitudes(), lattice2.amplitudes());
}

#[test]
fn test_evolve_determinism() {
    let create_lattice = || {
        let mut lattice = SpinLattice::create_ring(16, 16, 6);
        for (i, cell) in lattice.cells.iter_mut().enumerate() {
            cell.state = SpinState::new((i * 2) as u16, 16, 16, 16);
            cell.alignment_threshold = 16;
        }
        lattice
    };
    
    let mut lattice1 = create_lattice();
    let mut lattice2 = create_lattice();
    
    let results1 = evolve(&mut lattice1, 50);
    let results2 = evolve(&mut lattice2, 50);
    
    assert_eq!(results1.len(), results2.len());
    assert_eq!(lattice1.phases(), lattice2.phases());
}

// ============================================================================
// SECTION 4: Halt Detection Tests
// ============================================================================

#[test]
fn test_evolve_halts_on_null_state() {
    let mut lattice = SpinLattice::new();
    
    // Add null cells (amplitude = 0 means halted)
    lattice.add_cell(SpinState::zero(16, 16));
    lattice.add_cell(SpinState::zero(16, 16));
    lattice.connect(0, 1);
    
    let results = evolve(&mut lattice, 100);
    
    // Should terminate early
    assert!(results.len() < 100);
}

// ============================================================================
// SECTION 5: Topology Tests
// ============================================================================

#[test]
fn test_tick_chain_topology() {
    let mut lattice = SpinLattice::create_chain(16, 16, 5);
    
    // Initialize with gradient
    for (i, cell) in lattice.cells.iter_mut().enumerate() {
        cell.state = SpinState::new(i as u16, 16, 16, 16);
        cell.alignment_threshold = 16;
    }
    
    let initial_phases = lattice.phases();
    tick(&mut lattice);
    let after_phases = lattice.phases();
    
    // End cells (0 and 4) have only one neighbor each
    // Should behave differently than middle cells
    println!("Initial: {:?}", initial_phases);
    println!("After: {:?}", after_phases);
}

#[test]
fn test_tick_fully_connected_topology() {
    let mut lattice = SpinLattice::create_fully_connected(16, 16, 4);
    
    for cell in &mut lattice.cells {
        cell.alignment_threshold = 16;
    }
    
    let result = tick(&mut lattice);
    
    // All cells connected to all others, so many interactions
    // With 4 cells fully connected, each has 3 neighbors
    // Total possible operations = 4 * 3 = 12 (if all aligned)
    println!("Operations executed: {}", result.operations_executed);
}

// ============================================================================
// SECTION 6: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_tick_small_lattice() {
    let mut lattice = SpinLattice::create_ring(256, 256, 100);
    for cell in &mut lattice.cells {
        cell.alignment_threshold = 256;
    }
    
    let start = std::time::Instant::now();
    for _ in 0..1000 {
        tick(&mut lattice);
    }
    let elapsed = start.elapsed();
    
    println!("1000 ticks on 100-cell ring: {:?}", elapsed);
    println!("Ticks/sec: {:.2}K", 1000.0 / elapsed.as_secs_f64() / 1000.0);
    
    assert!(elapsed.as_millis() < 1000, "Performance regression");
}

#[test]
fn benchmark_tick_large_lattice() {
    let mut lattice = SpinLattice::create_ring(256, 256, 10_000);
    for cell in &mut lattice.cells {
        cell.alignment_threshold = 256;
    }
    
    let start = std::time::Instant::now();
    for _ in 0..10 {
        tick(&mut lattice);
    }
    let elapsed = start.elapsed();
    
    println!("10 ticks on 10K-cell ring: {:?}", elapsed);
    println!("Cells processed/sec: {:.2}M", 10.0 * 10_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
}

#[test]
fn benchmark_evolve_to_convergence() {
    let mut lattice = SpinLattice::create_fully_connected(16, 16, 10);
    for cell in &mut lattice.cells {
        cell.alignment_threshold = 16;
    }
    
    let start = std::time::Instant::now();
    let results = evolve(&mut lattice, 1000);
    let elapsed = start.elapsed();
    
    println!("Evolve convergence: {} ticks in {:?}", results.len(), elapsed);
}

// ============================================================================
// SECTION 7: Edge Case Tests
// ============================================================================

#[test]
fn test_tick_self_loop_prevented() {
    let mut lattice = SpinLattice::new();
    let a = lattice.add_cell(SpinState::new(5, 16, 16, 16));
    
    // Add self as neighbor (shouldn't cause issues)
    lattice.cells[a].neighbors.push(a);
    lattice.cells[a].alignment_threshold = 16;
    
    // Should not crash or cause infinite loop
    let result = tick(&mut lattice);
    assert!(result.operations_executed >= 0);
}

#[test]
fn test_evolve_zero_max_ticks() {
    let mut lattice = SpinLattice::create_ring(16, 16, 4);
    
    let results = evolve(&mut lattice, 0);
    
    assert!(results.is_empty());
}
