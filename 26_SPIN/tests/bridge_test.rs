//! Comprehensive Unit Tests for LatticeBridge
//! 
//! Tests distributed coordination including:
//! - Coherence predicate
//! - Update acceptance/rejection
//! - Convergence behavior
//! - Multi-node scenarios

use spin::bridge::{LatticeBridge, LatticeUpdate};
use spin::{SpinState, SpinLattice};

// ============================================================================
// SECTION 1: Bridge Creation Tests
// ============================================================================

#[test]
fn test_bridge_creation() {
    let bridge = LatticeBridge::new("node-1", 10);
    
    assert_eq!(bridge.node_id, "node-1");
    assert_eq!(bridge.coherence_threshold, 10);
    assert!((bridge.convergence_rate - 0.1).abs() < 0.01);
}

#[test]
fn test_bridge_different_thresholds() {
    let strict = LatticeBridge::new("strict", 1);
    let loose = LatticeBridge::new("loose", 100);
    
    assert_eq!(strict.coherence_threshold, 1);
    assert_eq!(loose.coherence_threshold, 100);
}

// ============================================================================
// SECTION 2: Coherence Predicate Tests
// ============================================================================

#[test]
fn test_coherent_update_accepted() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    // Distance 5 <= threshold 10: should be accepted
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(105, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(bridge.process_update(&mut lattice, update));
    // Phase should have adjusted toward 105
    assert!(lattice.cells[0].state.phase > 100);
    // Amplitude should sync
    assert_eq!(lattice.cells[0].state.amplitude, 200);
}

#[test]
fn test_incoherent_update_rejected() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    // Distance 50 > threshold 10: should be rejected
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(150, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(!bridge.process_update(&mut lattice, update));
    // Phase should remain unchanged
    assert_eq!(lattice.cells[0].state.phase, 100);
    // Amplitude should also be unchanged
    assert_eq!(lattice.cells[0].state.amplitude, 256);
}

#[test]
fn test_exact_phase_match() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    // Same phase: should be accepted
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(100, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(bridge.process_update(&mut lattice, update));
    assert_eq!(lattice.cells[0].state.phase, 100);
    assert_eq!(lattice.cells[0].state.amplitude, 200);
}

#[test]
fn test_threshold_boundary() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    // Distance exactly 10: should be accepted
    let update_at_boundary = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(110, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    assert!(bridge.process_update(&mut lattice, update_at_boundary));
    
    // Reset
    lattice.cells[0].state = SpinState::new(100, 256, 256, 256);
    
    // Distance 11 > threshold 10: should be rejected
    let update_over_boundary = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(111, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    assert!(!bridge.process_update(&mut lattice, update_over_boundary));
}

#[test]
fn test_wraparound_coherence() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(5, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    // Distance via wraparound: |5 - 250| = 11, but wrap distance = 256 - 11 = 245
    // Actually: min(245, 11) = 11 > 10, should be rejected
    let update_far = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(250, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    assert!(!bridge.process_update(&mut lattice, update_far));
    
    // Distance via wraparound: |5 - 251| = 246, wrap distance = 256 - 246 = 10
    // Should be accepted
    lattice.cells[0].state = SpinState::new(5, 256, 256, 256);
    let update_wrap = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(251, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    assert!(bridge.process_update(&mut lattice, update_wrap));
}

// ============================================================================
// SECTION 3: Convergence Behavior Tests
// ============================================================================

#[test]
fn test_convergence_direction_forward() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let mut bridge = LatticeBridge::new("node-1", 10);
    bridge.convergence_rate = 1.0; // Full step
    
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(105, 256, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    bridge.process_update(&mut lattice, update);
    
    // Should move toward 105 (forward direction)
    assert!(lattice.cells[0].state.phase > 100);
}

#[test]
fn test_convergence_direction_backward() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(105, 256, 256, 256));
    
    let mut bridge = LatticeBridge::new("node-1", 10);
    bridge.convergence_rate = 1.0;
    
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(100, 256, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    bridge.process_update(&mut lattice, update);
    
    // Should move toward 100 (backward direction)
    assert!(lattice.cells[0].state.phase < 105);
}

#[test]
fn test_convergence_rate_affects_step() {
    let mut lattice1 = SpinLattice::new();
    lattice1.add_cell(SpinState::new(100, 256, 256, 256));
    
    let mut lattice2 = SpinLattice::new();
    lattice2.add_cell(SpinState::new(100, 256, 256, 256));
    
    let mut slow_bridge = LatticeBridge::new("slow", 10);
    slow_bridge.convergence_rate = 0.1;
    
    let mut fast_bridge = LatticeBridge::new("fast", 10);
    fast_bridge.convergence_rate = 1.0;
    
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(110, 256, 256, 256),
        source_id: "remote".to_string(),
    };
    
    slow_bridge.process_update(&mut lattice1, update.clone());
    fast_bridge.process_update(&mut lattice2, update);
    
    // Fast bridge should make larger step
    let slow_step = lattice1.cells[0].state.phase - 100;
    let fast_step = lattice2.cells[0].state.phase - 100;
    
    assert!(fast_step >= slow_step);
}

// ============================================================================
// SECTION 4: Invalid Input Tests
// ============================================================================

#[test]
fn test_invalid_cell_id() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 256, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    let update = LatticeUpdate {
        cell_id: 999, // Invalid
        state: SpinState::new(105, 256, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(!bridge.process_update(&mut lattice, update));
}

#[test]
fn test_empty_lattice() {
    let mut lattice = SpinLattice::new();
    let bridge = LatticeBridge::new("node-1", 10);
    
    let update = LatticeUpdate {
        cell_id: 0,
        state: SpinState::new(100, 256, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(!bridge.process_update(&mut lattice, update));
}

// ============================================================================
// SECTION 5: Create Update Tests
// ============================================================================

#[test]
fn test_create_update_valid() {
    let mut lattice = SpinLattice::new();
    lattice.add_cell(SpinState::new(100, 200, 256, 256));
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    let update = bridge.create_update(&lattice, 0);
    
    assert!(update.is_some());
    let u = update.unwrap();
    assert_eq!(u.cell_id, 0);
    assert_eq!(u.state.phase, 100);
    assert_eq!(u.state.amplitude, 200);
    assert_eq!(u.source_id, "node-1");
}

#[test]
fn test_create_update_invalid_cell() {
    let lattice = SpinLattice::new();
    let bridge = LatticeBridge::new("node-1", 10);
    
    let update = bridge.create_update(&lattice, 0);
    
    assert!(update.is_none());
}

// ============================================================================
// SECTION 6: Serialization Tests
// ============================================================================

#[test]
fn test_lattice_update_serialization() {
    let update = LatticeUpdate {
        cell_id: 42,
        state: SpinState::new(100, 200, 256, 256),
        source_id: "node-1".to_string(),
    };
    
    let json = serde_json::to_string(&update).expect("serialize");
    let decoded: LatticeUpdate = serde_json::from_str(&json).expect("deserialize");
    
    assert_eq!(decoded.cell_id, 42);
    assert_eq!(decoded.state.phase, 100);
    assert_eq!(decoded.source_id, "node-1");
}

// ============================================================================
// SECTION 7: Multi-Cell Tests
// ============================================================================

#[test]
fn test_multi_cell_updates() {
    let mut lattice = SpinLattice::new();
    for i in 0..10 {
        lattice.add_cell(SpinState::new(i * 10, 256, 256, 256));
    }
    
    let bridge = LatticeBridge::new("node-1", 5);
    
    // Update cell 5 (phase 50) with coherent value
    let update = LatticeUpdate {
        cell_id: 5,
        state: SpinState::new(53, 200, 256, 256),
        source_id: "node-2".to_string(),
    };
    
    assert!(bridge.process_update(&mut lattice, update));
    
    // Only cell 5 should be affected
    for i in 0..10 {
        if i == 5 {
            assert_ne!(lattice.cells[i].state.phase, 50);
        } else {
            assert_eq!(lattice.cells[i].state.phase, i as u16 * 10);
        }
    }
}

// ============================================================================
// SECTION 8: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_bridge_updates() {
    let mut lattice = SpinLattice::new();
    for _ in 0..1000 {
        lattice.add_cell(SpinState::new(128, 256, 256, 256));
    }
    
    let bridge = LatticeBridge::new("node-1", 10);
    
    let start = std::time::Instant::now();
    for i in 0..10_000 {
        let update = LatticeUpdate {
            cell_id: i % 1000,
            state: SpinState::new(130, 256, 256, 256),
            source_id: "node-2".to_string(),
        };
        bridge.process_update(&mut lattice, update);
    }
    let elapsed = start.elapsed();
    
    println!("10K bridge updates: {:?}", elapsed);
    println!("Updates/sec: {:.2}K", 10_000.0 / elapsed.as_secs_f64() / 1000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression");
}
