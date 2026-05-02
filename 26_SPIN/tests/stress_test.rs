//! SPIN Stress Test Suite
//!
//! Comprehensive testing to validate SPIN paradigm under stress:
//! - High-volume operations
//! - Edge cases and boundary conditions
//! - Lattice scaling
//! - Determinism verification

use spin::spin_state::SpinState;
use spin::operations::{SpinOp, apply, op_from_gamma};
use spin::lattice::SpinLattice;
use std::time::Instant;

const N: u16 = 256;  // SPIN-256
const M: u16 = 256;

// ============================================================================
// HIGH-VOLUME OPERATION TESTS
// ============================================================================

#[test]
fn stress_million_spin_ratios() {
    let iterations = 1_000_000;
    let s1 = SpinState::new(42, 128, N, M);
    let s2 = SpinState::new(17, 64, N, M);
    
    let start = Instant::now();
    
    for _ in 0..iterations {
        let _ = s1.spin_ratio(&s2);
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();
    
    println!("\n📊 STRESS: 1M spin_ratio operations");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}M", ops_per_sec / 1_000_000.0);
    
    assert!(ops_per_sec > 50_000_000.0, "Should exceed 50M ops/sec");
}

#[test]
fn stress_mesh_operations() {
    let iterations = 500_000;
    let mut s1 = SpinState::new(100, 200, N, M);
    let s2 = SpinState::new(50, 100, N, M);
    
    let start = Instant::now();
    
    for _ in 0..iterations {
        s1 = apply(SpinOp::Mesh, s1, s2);
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();
    
    println!("\n📊 STRESS: 500K MESH operations");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}M", ops_per_sec / 1_000_000.0);
    println!("   Final state: phase={}, amp={}", s1.phase, s1.amplitude);
}

#[test]
fn stress_all_operations_sweep() {
    let iterations = 100_000;
    
    let operations = [
        SpinOp::Identity,
        SpinOp::Increment,
        SpinOp::Decrement,
        SpinOp::Negate,
        SpinOp::Mesh,
        SpinOp::Conjugate,
        SpinOp::Compare,
        SpinOp::Threshold,
    ];
    
    let s1 = SpinState::new(128, 128, N, M);
    let s2 = SpinState::new(64, 64, N, M);
    
    let start = Instant::now();
    
    for op in operations.iter().cycle().take(iterations) {
        let _ = apply(*op, s1, s2);
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();
    
    println!("\n📊 STRESS: 100K mixed operations");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}M", ops_per_sec / 1_000_000.0);
}

// ============================================================================
// EDGE CASE TESTS
// ============================================================================

#[test]
fn stress_boundary_phases() {
    // Test all boundary phase values
    for phase in [0u16, 1, N/2 - 1, N/2, N/2 + 1, N - 2, N - 1] {
        let s = SpinState::new(phase, 128, N, M);
        assert_eq!(s.phase, phase);
        
        // Test alignment at boundary
        let s_zero = SpinState::new(0, 128, N, M);
        let _ = s.is_aligned(&s_zero, 1);
    }
    
    println!("✅ Boundary phases tested successfully");
}

#[test]
fn stress_boundary_amplitudes() {
    // Test all boundary amplitude values
    for amp in [0u16, 1, M/2 - 1, M/2, M/2 + 1, M - 2, M - 1] {
        let s = SpinState::new(128, amp, N, M);
        assert_eq!(s.amplitude, amp);
    }
    
    println!("✅ Boundary amplitudes tested successfully");
}

#[test]
fn stress_zero_amplitude_operations() {
    let zero_amp = SpinState::new(100, 0, N, M);
    let normal = SpinState::new(50, 128, N, M);
    
    // Zero amplitude should not crash operations
    let _ = apply(SpinOp::Mesh, zero_amp, normal);
    let _ = apply(SpinOp::Increment, zero_amp, normal);
    let _ = zero_amp.spin_ratio(&normal);
    
    println!("✅ Zero amplitude operations handled correctly");
}

#[test]
fn stress_full_phase_cycle() {
    // Increment through all phase values
    let mut s = SpinState::new(0, 128, N, M);
    let inc = SpinState::new(1, 1, N, M);
    
    for expected in 0..N {
        assert_eq!(s.phase, expected % N);
        s = apply(SpinOp::Increment, inc, s);
    }
    
    // After N increments, should wrap to 0
    assert_eq!(s.phase, 0);
    
    println!("✅ Full phase cycle (256 increments) verified");
}

// ============================================================================
// DETERMINISM VERIFICATION
// ============================================================================

#[test]
fn stress_determinism() {
    let s1 = SpinState::new(137, 89, N, M);
    let s2 = SpinState::new(42, 200, N, M);
    
    // Run same sequence 1000 times and verify same result
    let mut results = Vec::with_capacity(1000);
    
    for _ in 0..1000 {
        let r1 = apply(SpinOp::Mesh, s1, s2);
        let r2 = apply(SpinOp::Negate, r1, s2);
        let r3 = apply(SpinOp::Increment, r2, s1);
        results.push((r3.phase, r3.amplitude));
    }
    
    // All results must be identical
    let first = results[0];
    assert!(results.iter().all(|r| *r == first), "Non-deterministic behavior detected!");
    
    println!("✅ Determinism verified over 1000 iterations");
}

#[test]
fn stress_commutative_mesh() {
    // MESH should be commutative: s1 ⊗ s2 = s2 ⊗ s1
    for phase1 in (0..N).step_by(16) {
        for phase2 in (0..N).step_by(16) {
            let s1 = SpinState::new(phase1, 100, N, M);
            let s2 = SpinState::new(phase2, 100, N, M);
            
            let r1 = apply(SpinOp::Mesh, s1, s2);
            let r2 = apply(SpinOp::Mesh, s2, s1);
            
            assert_eq!(r1.phase, r2.phase, 
                "MESH not commutative for phases {} and {}", phase1, phase2);
        }
    }
    
    println!("✅ MESH commutativity verified across 256 combinations");
}

// ============================================================================
// LATTICE SCALING TESTS
// ============================================================================

#[test]
fn stress_lattice_100_cells_ring() {
    let lattice = SpinLattice::create_ring(N, M, 100);
    
    assert_eq!(lattice.len(), 100);
    
    // Verify ring topology
    assert!(lattice.cells[0].neighbors.contains(&99));
    assert!(lattice.cells[99].neighbors.contains(&0));
    
    println!("\n📊 STRESS: 100-cell ring lattice created");
    println!("   Cells: {}", lattice.len());
    println!("   Ring verified: cell 0 <-> cell 99");
}

#[test]
fn stress_lattice_1000_cells_ring() {
    let start = Instant::now();
    let lattice = SpinLattice::create_ring(N, M, 1000);
    let elapsed = start.elapsed();
    
    assert_eq!(lattice.len(), 1000);
    
    println!("\n📊 STRESS: 1000-cell ring lattice");
    println!("   Creation time: {:?}", elapsed);
    println!("   Cells: {}", lattice.len());
}

#[test]
fn stress_lattice_fully_connected_50() {
    let size = 50;
    let start = Instant::now();
    let lattice = SpinLattice::create_fully_connected(N, M, size);
    let elapsed = start.elapsed();
    
    let connections = size * (size - 1) / 2;
    
    assert_eq!(lattice.len(), size);
    
    // Verify each cell has (size - 1) neighbors
    for cell in &lattice.cells {
        assert_eq!(cell.neighbors.len(), size - 1);
    }
    
    println!("\n📊 STRESS: {}-cell fully connected ({} edges)", size, connections);
    println!("   Creation time: {:?}", elapsed);
}

#[test]
fn stress_lattice_state_operations() {
    let mut lattice = SpinLattice::create_ring(N, M, 100);
    
    let start = Instant::now();
    
    // Perform 10000 state updates
    for i in 0..10000 {
        let idx = i % 100;
        let state = lattice.get_state(idx);
        let new_state = apply(SpinOp::Increment, SpinState::unit(N, M), state);
        lattice.set_state(idx, new_state);
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = 10000.0 / elapsed.as_secs_f64();
    
    println!("\n📊 STRESS: 10K lattice state updates");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}K", ops_per_sec / 1000.0);
}

// ============================================================================
// ALIGNMENT SEARCH PERFORMANCE
// ============================================================================

#[test]
fn stress_alignment_search() {
    let iterations = 100_000;
    let target = SpinState::new(128, 100, N, M);
    
    let states: Vec<SpinState> = (0..1000)
        .map(|i| SpinState::new((i * 3) as u16 % N, 100, N, M))
        .collect();
    
    let start = Instant::now();
    
    let mut matches = 0;
    for _ in 0..iterations {
        for s in &states {
            if target.is_aligned(s, 2) {
                matches += 1;
            }
        }
    }
    
    let elapsed = start.elapsed();
    let checks_per_sec = (iterations * 1000) as f64 / elapsed.as_secs_f64();
    
    println!("\n📊 STRESS: Alignment search (100M checks)");
    println!("   Time: {:?}", elapsed);
    println!("   Checks/sec: {:.2}M", checks_per_sec / 1_000_000.0);
    println!("   Matches found: {}", matches);
}

// ============================================================================
// CONTENT ADDRESSABLE MEMORY STRESS
// ============================================================================

#[test]
fn stress_content_addressing() {
    use std::collections::HashMap;
    
    // Create large content-addressable store
    let mut store: HashMap<u16, Vec<String>> = HashMap::new();
    
    for i in 0..10000_usize {
        let phase = (i * 17 + i / 100) as u16 % N;
        let name = format!("item_{}", i);
        store.entry(phase).or_insert_with(Vec::new).push(name);
    }
    
    // Perform similarity search
    let queries = 1000;
    let start = Instant::now();
    
    let mut total_results = 0;
    for i in 0..queries {
        let query_phase = (i * 13) as u16 % N;
        let threshold = 3;
        
        // Find all items within threshold
        for delta in 0..=threshold {
            let check_phase1 = (query_phase + delta) % N;
            let check_phase2 = (query_phase + N - delta) % N;
            
            if let Some(items) = store.get(&check_phase1) {
                total_results += items.len();
            }
            if delta > 0 {
                if let Some(items) = store.get(&check_phase2) {
                    total_results += items.len();
                }
            }
        }
    }
    
    let elapsed = start.elapsed();
    
    println!("\n📊 STRESS: Content-addressable store (10K items, 1K queries)");
    println!("   Time: {:?}", elapsed);
    println!("   Total results: {}", total_results);
    println!("   Queries/sec: {:.0}", queries as f64 / elapsed.as_secs_f64());
}

// ============================================================================
// SPIN STATE EXHAUSTIVE TESTS
// ============================================================================

#[test]
fn stress_all_phase_pairs() {
    // Test spin_ratio for all phase pairs (16x16 for SPIN-16)
    let n: u16 = 16;
    let m: u16 = 16;
    
    let start = Instant::now();
    
    for p1 in 0..n {
        for p2 in 0..n {
            let s1 = SpinState::new(p1, 8, n, m);
            let s2 = SpinState::new(p2, 8, n, m);
            
            let gamma = s1.spin_ratio(&s2);
            
            // Verify gamma calculation: γ = (p1 - p2) mod N
            let expected = (p1 + n - p2) % n;
            assert_eq!(gamma, expected, 
                "Unexpected gamma for phases ({}, {}): got {}, expected {}", 
                p1, p2, gamma, expected);
        }
    }
    
    let elapsed = start.elapsed();
    
    println!("\n📊 STRESS: All 256 phase pairs (SPIN-16)");
    println!("   Time: {:?}", elapsed);
    println!("   All gamma values verified");
}

#[test]
fn stress_gamma_to_op_exhaustive() {
    // Verify all 16 gamma values map to correct operations
    let expected_ops = [
        (0, SpinOp::Identity),
        (1, SpinOp::Increment),
        (2, SpinOp::Decrement),
        (3, SpinOp::Negate),
        (4, SpinOp::Mesh),
        (5, SpinOp::Split),
        (6, SpinOp::Amplify),
        (7, SpinOp::Attenuate),
        (8, SpinOp::Conjugate),
        (9, SpinOp::Project),
        (10, SpinOp::Compare),
        (11, SpinOp::Threshold),
        (12, SpinOp::Entangle),
        (13, SpinOp::Collapse),
        (14, SpinOp::Store),
        (15, SpinOp::Halt),
    ];
    
    for (gamma, expected) in expected_ops {
        let op = op_from_gamma(gamma);
        assert_eq!(op, expected, "Gamma {} should map to {:?}", gamma, expected);
    }
    
    println!("✅ All 16 gamma-to-op mappings verified");
}

#[test]
fn stress_operation_exhaustive() {
    // Run operations on representative states
    let n: u16 = 16;
    let m: u16 = 16;
    
    let operations = [
        (SpinOp::Identity, "Identity"),
        (SpinOp::Increment, "Increment"),
        (SpinOp::Decrement, "Decrement"),
        (SpinOp::Negate, "Negate"),
        (SpinOp::Mesh, "Mesh"),
        (SpinOp::Conjugate, "Conjugate"),
        (SpinOp::Amplify, "Amplify"),
        (SpinOp::Attenuate, "Attenuate"),
        (SpinOp::Compare, "Compare"),
        (SpinOp::Threshold, "Threshold"),
    ];
    
    let s1 = SpinState::new(5, 12, n, m);
    let s2 = SpinState::new(3, 8, n, m);
    
    println!("\n📊 STRESS: Operation exhaustive test");
    
    for (op, name) in operations {
        let result = apply(op, s1, s2);
        println!("   {} -> phase={}, amp={}", name, result.phase, result.amplitude);
    }
    
    println!("✅ All 10 operations executed successfully");
}

// ============================================================================
// SUMMARY
// ============================================================================

#[test]
fn stress_summary() {
    println!("\n");
    println!("═══════════════════════════════════════════════════════════════");
    println!("              SPIN STRESS TEST SUMMARY                          ");
    println!("═══════════════════════════════════════════════════════════════");
    println!("   Resolution: SPIN-{} (phase) × SPIN-{} (amplitude)", N, M);
    println!("   ");
    println!("   Test Categories:");
    println!("   ├── High-Volume Operations (1M+ ops)");
    println!("   ├── Edge Cases & Boundaries");
    println!("   ├── Determinism Verification");
    println!("   ├── Lattice Scaling (100-1000 cells)");
    println!("   ├── Alignment Search Performance");
    println!("   ├── Content-Addressable Memory");
    println!("   └── Exhaustive Phase/Operation Tests");
    println!("═══════════════════════════════════════════════════════════════");
}
