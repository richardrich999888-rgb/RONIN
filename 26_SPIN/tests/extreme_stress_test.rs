//! SPIN Extreme Stress Test Suite
//!
//! Ultimate stress testing to validate SPIN under extreme conditions:
//! - Multi-million operations
//! - Large-scale lattices
//! - Memory pressure testing
//! - Concurrent-style simulation
//! - Extreme edge cases

use spin::spin_state::SpinState;
use spin::operations::{SpinOp, apply, op_from_gamma};
use spin::lattice::SpinLattice;
use spin::spinvq::{SpinVQIndex, VECTOR_DIM};
use spin::engine::{tick, evolve};
use spin::register::{Counter, DFlipFlop, StateMachine};
use spin::bridge::{LatticeBridge, LatticeUpdate};
use spin::invariants::certify_spin_compliance;
use std::time::Instant;

const N: u16 = 256;
const M: u16 = 256;

// ============================================================================
// EXTREME VOLUME TESTS
// ============================================================================

#[test]
fn extreme_10m_spin_ratios() {
    let iterations = 10_000_000;
    let s1 = SpinState::new(42, 128, N, M);
    let s2 = SpinState::new(17, 64, N, M);
    
    let start = Instant::now();
    
    for _ in 0..iterations {
        std::hint::black_box(s1.spin_ratio(&s2));
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();
    
    println!("\n🔥 EXTREME: 10M spin_ratio operations");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}M", ops_per_sec / 1_000_000.0);
    
    assert!(ops_per_sec > 50_000_000.0, "Should exceed 50M ops/sec");
}

#[test]
fn extreme_5m_mixed_operations() {
    let iterations = 5_000_000;
    
    let operations = [
        SpinOp::Identity, SpinOp::Increment, SpinOp::Decrement, SpinOp::Negate,
        SpinOp::Mesh, SpinOp::Conjugate, SpinOp::Compare, SpinOp::Threshold,
    ];
    
    let s1 = SpinState::new(128, 128, N, M);
    let s2 = SpinState::new(64, 64, N, M);
    
    let start = Instant::now();
    
    for (i, op) in operations.iter().cycle().take(iterations).enumerate() {
        let _ = std::hint::black_box(apply(*op, s1, s2));
        if i % 1_000_000 == 0 && i > 0 {
            // Progress marker (won't print in test but useful for debugging)
        }
    }
    
    let elapsed = start.elapsed();
    let ops_per_sec = iterations as f64 / elapsed.as_secs_f64();
    
    println!("\n🔥 EXTREME: 5M mixed operations");
    println!("   Time: {:?}", elapsed);
    println!("   Ops/sec: {:.2}M", ops_per_sec / 1_000_000.0);
    
    assert!(ops_per_sec > 10_000_000.0, "Should exceed 10M ops/sec");
}

// ============================================================================
// LARGE LATTICE TESTS
// ============================================================================

#[test]
fn extreme_100k_cell_ring() {
    let size = 100_000;
    
    let start = Instant::now();
    let lattice = SpinLattice::create_ring(N, M, size);
    let creation_time = start.elapsed();
    
    assert_eq!(lattice.len(), size);
    assert!(lattice.cells[0].neighbors.contains(&(size - 1)));
    
    // Time to extract all phases
    let start = Instant::now();
    let phases = lattice.phases();
    let extraction_time = start.elapsed();
    
    println!("\n🔥 EXTREME: 100K-cell ring lattice");
    println!("   Creation time: {:?}", creation_time);
    println!("   Phase extraction: {:?}", extraction_time);
    println!("   First phase: {}, Last phase: {}", phases[0], phases[size-1]);
    
    assert!(creation_time.as_secs() < 5, "Creation too slow");
}

#[test]
fn extreme_10k_cell_evolution() {
    let size = 10_000;
    let mut lattice = SpinLattice::create_ring(N, M, size);
    
    // Set varying phases
    for (i, cell) in lattice.cells.iter_mut().enumerate() {
        cell.state = SpinState::new((i as u16 * 7) % N, 128, N, M);
        cell.alignment_threshold = 256; // Always aligned
    }
    
    let start = Instant::now();
    let results = evolve(&mut lattice, 100);
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: 10K-cell lattice evolution");
    println!("   Evolution ticks: {}", results.len());
    println!("   Total time: {:?}", elapsed);
    println!("   Avg time per tick: {:?}", elapsed / results.len() as u32);
}

#[test]
fn extreme_fully_connected_100() {
    let size = 100;
    
    let start = Instant::now();
    let lattice = SpinLattice::create_fully_connected(N, M, size);
    let creation_time = start.elapsed();
    
    let total_edges = size * (size - 1);
    
    println!("\n🔥 EXTREME: 100-cell fully connected ({} edges)", total_edges);
    println!("   Creation time: {:?}", creation_time);
    
    // Verify connectivity
    for cell in &lattice.cells {
        assert_eq!(cell.neighbors.len(), size - 1);
    }
    
    assert!(creation_time.as_millis() < 500, "Creation too slow");
}

// ============================================================================
// SPINVQ STRESS TESTS
// ============================================================================

fn random_vector(seed: usize) -> Vec<f32> {
    (0..VECTOR_DIM)
        .map(|i| {
            let s = (seed * VECTOR_DIM + i) * 1103515245 + 12345;
            (s % 1000) as f32 / 1000.0
        })
        .collect()
}

#[test]
fn extreme_spinvq_100k_vectors() {
    let size = 100_000;
    
    let start = Instant::now();
    let mut index = SpinVQIndex::new_compressed();
    for i in 0..size {
        index.add(&random_vector(i));
    }
    let build_time = start.elapsed();
    
    println!("\n🔥 EXTREME: SPIN-VQ 100K vectors");
    println!("   Build time: {:?}", build_time);
    println!("   Vectors/sec: {:.2}K", size as f64 / build_time.as_secs_f64() / 1000.0);
    println!("   Memory: {:.2} MB", index.memory_bytes() as f64 / 1_000_000.0);
    println!("   Compression: {:.0}x", index.compression_ratio());
    
    // Search performance
    let query = random_vector(42);
    let start = Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(index.search_phase_only(&query, 10));
    }
    let search_time = start.elapsed();
    
    println!("   1K searches: {:?}", search_time);
    println!("   QPS: {:.0}", 1000.0 / search_time.as_secs_f64());
}

#[test]
fn extreme_spinvq_range_search() {
    let size = 50_000;
    let mut index = SpinVQIndex::new_compressed();
    
    for i in 0..size {
        index.add(&random_vector(i));
    }
    
    let query = random_vector(12345);
    
    // Test various thresholds
    for threshold in [5u8, 10, 20, 50] {
        let start = Instant::now();
        let results = index.phase_range_search(&query, threshold);
        let elapsed = start.elapsed();
        
        println!("   Threshold {}: {} results in {:?}", threshold, results.len(), elapsed);
    }
}

// ============================================================================
// REGISTER/COUNTER STRESS TESTS
// ============================================================================

#[test]
fn extreme_counter_1m_ticks() {
    let mut counter = Counter::new(1, N, M);
    
    let clock_low = SpinState::new(128, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    let iterations = 1_000_000;
    
    let start = Instant::now();
    for _ in 0..iterations {
        counter.tick(&clock_low);
        counter.tick(&clock_high);
    }
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: Counter 1M ticks");
    println!("   Time: {:?}", elapsed);
    println!("   Ticks/sec: {:.2}M", iterations as f64 / elapsed.as_secs_f64() / 1_000_000.0);
    println!("   Final count: {}", counter.count());
}

#[test]
fn extreme_dff_chain_1000() {
    let chain_length = 1000;
    let mut dffs: Vec<DFlipFlop> = (0..chain_length)
        .map(|i| DFlipFlop::new(i as u64, N, M))
        .collect();
    
    let clock_low = SpinState::new(128, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    // Shift a value through the chain
    dffs[0].set_d(SpinState::new(42, M, N, M));
    
    let start = Instant::now();
    
    for _ in 0..chain_length {
        // Collect Q values first to avoid borrow issues
        let q_values: Vec<SpinState> = dffs.iter().map(|dff| dff.q()).collect();
        
        // Propagate through chain
        for i in 1..chain_length {
            dffs[i].set_d(q_values[i-1]);
        }
        
        // Clock all DFFs
        for dff in &mut dffs {
            dff.clock(&clock_low);
            dff.clock(&clock_high);
        }
    }
    
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: 1000-DFF shift register chain");
    println!("   Time: {:?}", elapsed);
    println!("   Final value at end: phase={}", dffs[chain_length-1].q().phase);
}

#[test]
fn extreme_fsm_100k_transitions() {
    let mut fsm = StateMachine::new(1, 0, N, M);
    
    // Create a 16-state counter
    for state in (0..N).step_by(16) {
        fsm.add_transition(state, 1, (state + 16) % N);
        fsm.add_transition(state, 0, state);
    }
    
    let clock_low = SpinState::new(128, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    let iterations = 100_000;
    
    let start = Instant::now();
    for _ in 0..iterations {
        fsm.clock(&clock_low, 1);
        fsm.clock(&clock_high, 1);
    }
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: FSM 100K transitions");
    println!("   Time: {:?}", elapsed);
    println!("   Transitions/sec: {:.2}M", iterations as f64 / elapsed.as_secs_f64() / 1_000_000.0);
}

// ============================================================================
// BRIDGE/DISTRIBUTED STRESS TESTS
// ============================================================================

#[test]
fn extreme_bridge_100k_updates() {
    let mut lattice = SpinLattice::new();
    for i in 0..1000 {
        lattice.add_cell(SpinState::new((i as u16 * 3) % N, 128, N, M));
    }
    
    let bridge = LatticeBridge::new("node-1", 20);
    
    let iterations = 100_000;
    let start = Instant::now();
    
    let mut accepted = 0;
    let mut rejected = 0;
    
    for i in 0..iterations {
        let cell_id = i % 1000;
        let local_phase = lattice.cells[cell_id].state.phase;
        let remote_phase = (local_phase + (i as u16 % 30)) % N; // Some coherent, some not
        
        let update = LatticeUpdate {
            cell_id,
            state: SpinState::new(remote_phase, 128, N, M),
            source_id: format!("node-{}", i % 10),
        };
        
        if bridge.process_update(&mut lattice, update) {
            accepted += 1;
        } else {
            rejected += 1;
        }
    }
    
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: Bridge 100K updates");
    println!("   Time: {:?}", elapsed);
    println!("   Updates/sec: {:.2}K", iterations as f64 / elapsed.as_secs_f64() / 1000.0);
    println!("   Accepted: {}, Rejected: {}", accepted, rejected);
}

// ============================================================================
// CERTIFICATION STRESS
// ============================================================================

#[test]
fn extreme_certification_1000x() {
    let start = Instant::now();
    
    for _ in 0..1000 {
        let result = certify_spin_compliance();
        assert!(result.compliant, "Certification failed!");
    }
    
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: 1000 full certifications");
    println!("   Time: {:?}", elapsed);
    println!("   Certifications/sec: {:.2}", 1000.0 / elapsed.as_secs_f64());
}

// ============================================================================
// MEMORY PRESSURE TESTS
// ============================================================================

#[test]
fn extreme_memory_allocation_cycles() {
    let cycles = 100;
    let size = 10_000;
    
    let start = Instant::now();
    
    for _ in 0..cycles {
        let lattice = SpinLattice::create_ring(N, M, size);
        std::hint::black_box(lattice.len());
    }
    
    let elapsed = start.elapsed();
    
    println!("\n🔥 EXTREME: 100 allocation cycles (10K cells each)");
    println!("   Time: {:?}", elapsed);
    println!("   Cycles/sec: {:.2}", cycles as f64 / elapsed.as_secs_f64());
}

// ============================================================================
// COMPREHENSIVE SUMMARY
// ============================================================================

#[test]
fn extreme_summary() {
    println!("\n");
    println!("════════════════════════════════════════════════════════════════");
    println!("            🔥 SPIN EXTREME STRESS TEST SUMMARY 🔥             ");
    println!("════════════════════════════════════════════════════════════════");
    println!("   Resolution: SPIN-{} × SPIN-{}", N, M);
    println!("   ");
    println!("   Test Categories:");
    println!("   ├── 10M+ Operation Volume Tests");
    println!("   ├── 100K Cell Lattice Scaling");
    println!("   ├── 100K Vector SPIN-VQ Index");
    println!("   ├── 1M Counter Ticks");
    println!("   ├── 1000-DFF Shift Register");
    println!("   ├── 100K FSM Transitions");
    println!("   ├── 100K Distributed Bridge Updates");
    println!("   ├── 1000x Certification Cycles");
    println!("   └── Memory Pressure Testing");
    println!("════════════════════════════════════════════════════════════════");
}
