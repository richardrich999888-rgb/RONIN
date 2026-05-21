//! Comprehensive Unit Tests for Register Module
//! 
//! Tests sequential logic components:
//! - RegisterCell
//! - DFlipFlop
//! - Counter
//! - StateMachine

use spin::register::{RegisterCell, ClockEdge, DFlipFlop, Counter, StateMachine};
use spin::SpinState;

const N: u16 = 16;
const M: u16 = 16;

// ============================================================================
// SECTION 1: RegisterCell Tests
// ============================================================================

#[test]
fn test_register_cell_creation() {
    let reg = RegisterCell::new(42, SpinState::new(5, 10, N, M));
    
    assert_eq!(reg.id, 42);
    assert_eq!(reg.output().phase, 5);
    assert_eq!(reg.output().amplitude, 10);
    assert_eq!(reg.clock_threshold, 1);
    assert_eq!(reg.edge_type, ClockEdge::Rising);
}

#[test]
fn test_register_cell_with_threshold() {
    let reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_threshold(5);
    
    assert_eq!(reg.clock_threshold, 5);
}

#[test]
fn test_register_cell_with_edge() {
    let reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Falling);
    
    assert_eq!(reg.edge_type, ClockEdge::Falling);
}

#[test]
fn test_register_rising_edge_capture() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Rising)
        .with_threshold(1);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    reg.set_input(SpinState::new(7, M, N, M));
    
    // Clock low - no capture
    let captured = reg.evolve(&clock_low);
    assert!(!captured);
    assert_eq!(reg.output().phase, 0);
    
    // Rising edge - capture
    let captured = reg.evolve(&clock_high);
    assert!(captured);
    assert_eq!(reg.output().phase, 7);
    
    // Clock stays high - no capture
    reg.set_input(SpinState::new(10, M, N, M));
    let captured = reg.evolve(&clock_high);
    assert!(!captured);
    assert_eq!(reg.output().phase, 7);
}

#[test]
fn test_register_falling_edge_capture() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Falling)
        .with_threshold(1);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    reg.set_input(SpinState::new(5, M, N, M));
    
    // Start with clock high
    reg.evolve(&clock_high);
    
    // Falling edge - should capture
    let captured = reg.evolve(&clock_low);
    assert!(captured);
    assert_eq!(reg.output().phase, 5);
}

#[test]
fn test_register_both_edges_capture() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Both)
        .with_threshold(1);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    // Rising edge
    reg.set_input(SpinState::new(3, M, N, M));
    reg.evolve(&clock_low);
    let captured = reg.evolve(&clock_high);
    assert!(captured);
    assert_eq!(reg.output().phase, 3);
    
    // Falling edge
    reg.set_input(SpinState::new(9, M, N, M));
    let captured = reg.evolve(&clock_low);
    assert!(captured);
    assert_eq!(reg.output().phase, 9);
}

#[test]
fn test_register_force_capture() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M));
    
    reg.set_input(SpinState::new(12, M, N, M));
    reg.force_capture();
    
    assert_eq!(reg.output().phase, 12);
    assert_eq!(reg.capture_count, 1);
}

#[test]
fn test_register_reset() {
    let mut reg = RegisterCell::new(0, SpinState::new(10, M, N, M));
    
    reg.reset();
    
    assert!(reg.is_reset());
    assert_eq!(reg.output().phase, 0);
    assert_eq!(reg.output().amplitude, 0);
}

#[test]
fn test_register_capture_count() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Rising)
        .with_threshold(1);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    for i in 0..5 {
        reg.set_input(SpinState::new(i, M, N, M));
        reg.evolve(&clock_low);
        reg.evolve(&clock_high);
    }
    
    assert_eq!(reg.capture_count, 5);
}

// ============================================================================
// SECTION 2: DFlipFlop Tests
// ============================================================================

#[test]
fn test_dff_creation() {
    let dff = DFlipFlop::new(1, N, M);
    
    assert_eq!(dff.q().phase, 0);
    assert_eq!(dff.q().amplitude, 0);
}

#[test]
fn test_dff_set_d_and_clock() {
    let mut dff = DFlipFlop::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    dff.set_d(SpinState::new(7, M, N, M));
    dff.clock(&clock_low);
    assert_eq!(dff.q().phase, 0); // Not captured yet
    
    dff.clock(&clock_high);
    assert_eq!(dff.q().phase, 7); // Captured on rising edge
}

#[test]
fn test_dff_q_not() {
    let mut dff = DFlipFlop::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    dff.set_d(SpinState::new(0, M, N, M));
    dff.clock(&clock_low);
    dff.clock(&clock_high);
    
    // Q' should be inverted (phase + N/2)
    let q = dff.q();
    let q_not = dff.q_not();
    
    assert_eq!(q_not.phase, (q.phase + N / 2) % N);
}

#[test]
fn test_dff_multiple_cycles() {
    let mut dff = DFlipFlop::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    for phase in [3, 7, 11, 15] {
        dff.set_d(SpinState::new(phase, M, N, M));
        dff.clock(&clock_low);
        dff.clock(&clock_high);
        assert_eq!(dff.q().phase, phase);
    }
}

// ============================================================================
// SECTION 3: Counter Tests
// ============================================================================

#[test]
fn test_counter_creation() {
    let counter = Counter::new(1, N, M);
    assert_eq!(counter.count(), 0);
}

#[test]
fn test_counter_increment() {
    let mut counter = Counter::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    for i in 1..=5 {
        counter.tick(&clock_low);
        counter.tick(&clock_high);
        assert_eq!(counter.count(), i);
    }
}

#[test]
fn test_counter_with_custom_increment() {
    let mut counter = Counter::new(1, N, M).with_increment(2);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    counter.tick(&clock_low);
    counter.tick(&clock_high);
    assert_eq!(counter.count(), 2);
    
    counter.tick(&clock_low);
    counter.tick(&clock_high);
    assert_eq!(counter.count(), 4);
}

#[test]
fn test_counter_overflow() {
    let mut counter = Counter::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    // Count up to N (should wrap to 0)
    for _ in 0..N {
        counter.tick(&clock_low);
        counter.tick(&clock_high);
    }
    
    assert_eq!(counter.count(), 0);
}

#[test]
fn test_counter_reset() {
    let mut counter = Counter::new(1, N, M);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    for _ in 0..5 {
        counter.tick(&clock_low);
        counter.tick(&clock_high);
    }
    
    assert_eq!(counter.count(), 5);
    
    counter.reset();
    assert_eq!(counter.count(), 0);
}

// ============================================================================
// SECTION 4: StateMachine Tests
// ============================================================================

#[test]
fn test_fsm_creation() {
    let fsm = StateMachine::new(1, 0, N, M);
    assert_eq!(fsm.state(), 0);
}

#[test]
fn test_fsm_transitions() {
    let mut fsm = StateMachine::new(1, 0, N, M);
    
    // IDLE(0) -> RUNNING(4) -> DONE(8)
    fsm.add_transition(0, 1, 4);
    fsm.add_transition(4, 1, 8);
    fsm.add_transition(8, 0, 0);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    assert_eq!(fsm.state(), 0); // IDLE
    
    fsm.clock(&clock_low, 1);
    fsm.clock(&clock_high, 1);
    assert_eq!(fsm.state(), 4); // RUNNING
    
    fsm.clock(&clock_low, 1);
    fsm.clock(&clock_high, 1);
    assert_eq!(fsm.state(), 8); // DONE
    
    fsm.clock(&clock_low, 0);
    fsm.clock(&clock_high, 0);
    assert_eq!(fsm.state(), 0); // IDLE
}

#[test]
fn test_fsm_no_matching_transition() {
    let mut fsm = StateMachine::new(1, 0, N, M);
    fsm.add_transition(0, 1, 4);
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    // Input 2 has no transition from state 0
    fsm.clock(&clock_low, 2);
    fsm.clock(&clock_high, 2);
    
    assert_eq!(fsm.state(), 0); // Should stay in current state
}

#[test]
fn test_fsm_complex_machine() {
    let mut fsm = StateMachine::new(1, 0, N, M);
    
    // 4-state counter with enable:
    // 0 -> 4 -> 8 -> 12 -> 0 (with input 1)
    // Stay in current state with input 0
    for from in [0u16, 4, 8, 12] {
        let to = (from + 4) % 16;
        fsm.add_transition(from, 1, to);
        fsm.add_transition(from, 0, from);
    }
    
    let clock_low = SpinState::new(8, M, N, M);
    let clock_high = SpinState::new(0, M, N, M);
    
    // Count with enable
    for expected in [4, 8, 12, 0] {
        fsm.clock(&clock_low, 1);
        fsm.clock(&clock_high, 1);
        assert_eq!(fsm.state(), expected);
    }
    
    // Hold with no enable
    for _ in 0..3 {
        fsm.clock(&clock_low, 0);
        fsm.clock(&clock_high, 0);
        assert_eq!(fsm.state(), 0);
    }
}

// ============================================================================
// SECTION 5: Edge Detection Tests
// ============================================================================

#[test]
fn test_clock_alignment_boundary() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Rising)
        .with_threshold(2);
    
    reg.set_input(SpinState::new(5, M, N, M));
    
    // Clock at threshold boundary
    let clock_at_threshold = SpinState::new(2, M, N, M);
    reg.evolve(&SpinState::new(8, M, N, M)); // Clock low
    let captured = reg.evolve(&clock_at_threshold);
    
    // Should capture since 2 <= threshold(2)
    assert!(captured);
}

#[test]
fn test_clock_wraparound_alignment() {
    let mut reg = RegisterCell::new(0, SpinState::zero(N, M))
        .with_edge(ClockEdge::Rising)
        .with_threshold(2);
    
    reg.set_input(SpinState::new(5, M, N, M));
    
    // Clock near wrap (phase = 14, 15 should be aligned with 0)
    let clock_near_wrap = SpinState::new(15, M, N, M);
    reg.evolve(&SpinState::new(8, M, N, M)); // Clock low
    let captured = reg.evolve(&clock_near_wrap);
    
    assert!(captured); // 15 is within 2 steps of 0 (wrapping)
}

// ============================================================================
// SECTION 6: Benchmark Tests
// ============================================================================

#[test]
fn benchmark_register_evolve() {
    let mut reg = RegisterCell::new(0, SpinState::zero(256, 256))
        .with_edge(ClockEdge::Rising);
    
    let clock_low = SpinState::new(128, 256, 256, 256);
    let clock_high = SpinState::new(0, 256, 256, 256);
    
    let start = std::time::Instant::now();
    for i in 0..100_000 {
        reg.set_input(SpinState::new((i % 256) as u16, 256, 256, 256));
        reg.evolve(&clock_low);
        reg.evolve(&clock_high);
    }
    let elapsed = start.elapsed();
    
    println!("100K register cycles: {:?}", elapsed);
    println!("Cycles/sec: {:.2}M", 100_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression");
}

#[test]
fn benchmark_counter() {
    let mut counter = Counter::new(1, 256, 256);
    
    let clock_low = SpinState::new(128, 256, 256, 256);
    let clock_high = SpinState::new(0, 256, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..100_000 {
        counter.tick(&clock_low);
        counter.tick(&clock_high);
    }
    let elapsed = start.elapsed();
    
    println!("100K counter ticks: {:?}", elapsed);
    println!("Counts/sec: {:.2}M", 100_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression");
}

#[test]
fn benchmark_fsm() {
    let mut fsm = StateMachine::new(1, 0, 256, 256);
    
    // Add many transitions
    for from in (0..256).step_by(4) {
        fsm.add_transition(from as u16, 1, ((from + 4) % 256) as u16);
    }
    
    let clock_low = SpinState::new(128, 256, 256, 256);
    let clock_high = SpinState::new(0, 256, 256, 256);
    
    let start = std::time::Instant::now();
    for _ in 0..100_000 {
        fsm.clock(&clock_low, 1);
        fsm.clock(&clock_high, 1);
    }
    let elapsed = start.elapsed();
    
    println!("100K FSM transitions: {:?}", elapsed);
    println!("Transitions/sec: {:.2}M", 100_000.0 / elapsed.as_secs_f64() / 1_000_000.0);
    
    assert!(elapsed.as_millis() < 500, "Performance regression");
}
