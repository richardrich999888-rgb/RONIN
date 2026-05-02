//! Register Module - RFC-SPIN-0007 Sequential Logic
//!
//! Implements phase-locked state capture for sequential logic.
//! This module enables registers, counters, and state machines in SPIN.
//!
//! PATENT CLAIM: Phase-aligned clock edge detection for state capture in
//! rotational computing systems.

use crate::spin_state::SpinState;

/// Cell type enum for distinguishing combinational vs sequential cells
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellType {
    /// Standard combinational cell (immediate output)
    Combinational,
    /// Register cell (captures on clock edge)
    Register,
    /// Input cell (external data source)
    Input,
    /// Output cell (external data sink)
    Output,
}

/// Clock edge type for register capture semantics
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockEdge {
    /// Capture when clock transitions from non-aligned to aligned
    Rising,
    /// Capture when clock transitions from aligned to non-aligned
    Falling,
    /// Capture on any transition
    Both,
}

/// Register cell implementing RFC-0007 memory model
///
/// A register captures its input only when the clock signal aligns,
/// providing temporal isolation for sequential logic.
#[derive(Clone, Debug)]
pub struct RegisterCell {
    /// Unique identifier
    pub id: u64,
    /// Current output state (what the register outputs)
    pub output_state: SpinState,
    /// Captured state (internal latch)
    captured_state: SpinState,
    /// Input state (what's being presented to the register)
    input_state: SpinState,
    /// Clock alignment threshold
    pub clock_threshold: u16,
    /// Clock edge type
    pub edge_type: ClockEdge,
    /// Was aligned on previous tick (for edge detection)
    was_aligned: bool,
    /// Number of captures performed
    pub capture_count: u64,
}

impl RegisterCell {
    /// Create a new register cell with initial state
    pub fn new(id: u64, initial_state: SpinState) -> Self {
        Self {
            id,
            output_state: initial_state,
            captured_state: initial_state,
            input_state: initial_state,
            clock_threshold: 1,
            edge_type: ClockEdge::Rising,
            was_aligned: false,
            capture_count: 0,
        }
    }

    /// Create a register with specific clock threshold
    pub fn with_threshold(mut self, threshold: u16) -> Self {
        self.clock_threshold = threshold;
        self
    }

    /// Create a register with specific edge type
    pub fn with_edge(mut self, edge: ClockEdge) -> Self {
        self.edge_type = edge;
        self
    }

    /// Set the input state (called by lattice before evolution)
    pub fn set_input(&mut self, input: SpinState) {
        self.input_state = input;
    }

    /// Check if clock is currently aligned (high)
    /// Clock is considered "high" when its phase is near 0 (within threshold)
    fn is_clock_aligned(&self, clock: &SpinState) -> bool {
        // Clock is high when phase is near 0
        let n = clock.n;
        let phase = clock.phase;
        let threshold = self.clock_threshold;
        
        // Check if phase is within threshold of 0 (wrapping)
        phase <= threshold || phase >= n.saturating_sub(threshold)
    }

    /// Evolve the register based on clock state
    ///
    /// Returns true if a capture occurred
    pub fn evolve(&mut self, clock: &SpinState) -> bool {
        let currently_aligned = self.is_clock_aligned(clock);
        
        let should_capture = match self.edge_type {
            ClockEdge::Rising => currently_aligned && !self.was_aligned,
            ClockEdge::Falling => !currently_aligned && self.was_aligned,
            ClockEdge::Both => currently_aligned != self.was_aligned,
        };

        if should_capture {
            self.captured_state = self.input_state;
            self.capture_count += 1;
        }

        // Output is always the captured state (temporal isolation)
        self.output_state = self.captured_state;
        self.was_aligned = currently_aligned;

        should_capture
    }

    /// Force a capture (for initialization or reset)
    pub fn force_capture(&mut self) {
        self.captured_state = self.input_state;
        self.output_state = self.captured_state;
        self.capture_count += 1;
    }

    /// Get current output state
    pub fn output(&self) -> SpinState {
        self.output_state
    }

    /// Get the input state (for debugging)
    pub fn input(&self) -> SpinState {
        self.input_state
    }

    /// Check if register is in reset state (null output)
    pub fn is_reset(&self) -> bool {
        self.output_state.is_null()
    }

    /// Reset the register to zero state
    pub fn reset(&mut self) {
        let n = self.output_state.n;
        let m = self.output_state.m;
        self.captured_state = SpinState::zero(n, m);
        self.output_state = SpinState::zero(n, m);
        self.input_state = SpinState::zero(n, m);
        self.was_aligned = false;
    }
}

/// D Flip-Flop: Captures D input on rising clock edge
pub struct DFlipFlop {
    pub register: RegisterCell,
}

impl DFlipFlop {
    pub fn new(id: u64, n: u16, m: u16) -> Self {
        Self {
            register: RegisterCell::new(id, SpinState::zero(n, m))
                .with_edge(ClockEdge::Rising),
        }
    }

    /// Set D input
    pub fn set_d(&mut self, d: SpinState) {
        self.register.set_input(d);
    }

    /// Clock the flip-flop, returns true if Q changed
    pub fn clock(&mut self, clk: &SpinState) -> bool {
        self.register.evolve(clk)
    }

    /// Get Q output
    pub fn q(&self) -> SpinState {
        self.register.output()
    }

    /// Get Q' (inverted output)
    pub fn q_not(&self) -> SpinState {
        let q = self.register.output();
        SpinState::new((q.phase + q.n / 2) % q.n, q.amplitude, q.n, q.m)
    }
}

/// Counter: Increments on each clock cycle
pub struct Counter {
    pub register: RegisterCell,
    increment: u16,
    /// Whether next value has been prepared for capture
    prepared: bool,
}

impl Counter {
    pub fn new(id: u64, n: u16, m: u16) -> Self {
        Self {
            register: RegisterCell::new(id, SpinState::zero(n, m))
                .with_edge(ClockEdge::Rising),
            increment: 1,
            prepared: false,
        }
    }

    /// Set increment step
    pub fn with_increment(mut self, inc: u16) -> Self {
        self.increment = inc;
        self
    }

    /// Prepare the next count value (call before rising edge)
    fn prepare_next(&mut self) {
        if !self.prepared {
            let current = self.register.output();
            let next_phase = (current.phase + self.increment) % current.n;
            let next = SpinState::new(next_phase, current.amplitude, current.n, current.m);
            self.register.set_input(next);
            self.prepared = true;
        }
    }

    /// Tick the counter with given clock state
    /// Returns true if count incremented
    pub fn tick(&mut self, clk: &SpinState) -> bool {
        self.prepare_next();
        let captured = self.register.evolve(clk);
        if captured {
            self.prepared = false; // Reset for next cycle
        }
        captured
    }

    /// Legacy clock method - use tick() for new code
    pub fn clock(&mut self, clk: &SpinState) -> bool {
        self.tick(clk)
    }

    /// Get current count (as phase value)
    pub fn count(&self) -> u16 {
        self.register.output().phase
    }

    /// Reset counter to zero
    pub fn reset(&mut self) {
        self.register.reset();
        self.prepared = false;
    }
}

/// State Machine: Phase-encoded state with transitions
pub struct StateMachine {
    pub register: RegisterCell,
    /// Map from (current_state, input) -> next_state as phase offsets
    transitions: Vec<(u16, u16, u16)>, // (from_phase, input_phase, to_phase)
}

impl StateMachine {
    pub fn new(id: u64, initial_state: u16, n: u16, m: u16) -> Self {
        Self {
            register: RegisterCell::new(id, SpinState::new(initial_state, m, n, m))
                .with_edge(ClockEdge::Rising),
            transitions: Vec::new(),
        }
    }

    /// Add a state transition
    pub fn add_transition(&mut self, from: u16, input: u16, to: u16) {
        self.transitions.push((from, input, to));
    }

    /// Compute next state based on input
    fn compute_next(&self, input: u16) -> SpinState {
        let current = self.register.output();
        let current_phase = current.phase;

        for &(from, inp, to) in &self.transitions {
            if from == current_phase && inp == input {
                return SpinState::new(to, current.amplitude, current.n, current.m);
            }
        }

        // No matching transition, stay in current state
        current
    }

    /// Clock the state machine with input
    pub fn clock(&mut self, clk: &SpinState, input: u16) -> bool {
        let next = self.compute_next(input);
        self.register.set_input(next);
        self.register.evolve(clk)
    }

    /// Get current state as phase
    pub fn state(&self) -> u16 {
        self.register.output().phase
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: u16 = 16;
    const M: u16 = 16;

    #[test]
    fn test_register_creation() {
        let reg = RegisterCell::new(1, SpinState::unit(N, M));
        assert_eq!(reg.id, 1);
        assert_eq!(reg.output().phase, 0);
        assert_eq!(reg.output().amplitude, M);
    }

    #[test]
    fn test_register_capture_on_rising_edge() {
        let mut reg = RegisterCell::new(1, SpinState::zero(N, M))
            .with_edge(ClockEdge::Rising)
            .with_threshold(1);

        // Initial state
        assert_eq!(reg.output().phase, 0);

        // Set input to phase 5
        reg.set_input(SpinState::new(5, M, N, M));

        // Clock low (not aligned) - should not capture
        let clock_low = SpinState::new(8, M, N, M); // 8 is far from 0
        reg.evolve(&clock_low);
        assert_eq!(reg.output().phase, 0); // Still 0

        // Clock rises (becomes aligned) - should capture
        let clock_high = SpinState::new(0, M, N, M); // 0 is aligned with 0
        let captured = reg.evolve(&clock_high);
        assert!(captured);
        assert_eq!(reg.output().phase, 5); // Now 5

        // Clock still high - should not capture again
        reg.set_input(SpinState::new(10, M, N, M));
        let captured = reg.evolve(&clock_high);
        assert!(!captured);
        assert_eq!(reg.output().phase, 5); // Still 5

        println!("✅ Register rising edge capture works");
    }

    #[test]
    fn test_d_flip_flop() {
        let mut dff = DFlipFlop::new(1, N, M);

        let clock_low = SpinState::new(8, M, N, M);
        let clock_high = SpinState::new(0, M, N, M);

        // Set D = 7
        dff.set_d(SpinState::new(7, M, N, M));

        // Clock low
        dff.clock(&clock_low);
        assert_eq!(dff.q().phase, 0); // Not captured yet

        // Rising edge
        dff.clock(&clock_high);
        assert_eq!(dff.q().phase, 7); // Captured!

        println!("✅ D Flip-Flop works");
    }

    #[test]
    fn test_counter() {
        let mut counter = Counter::new(1, N, M);

        let clock_low = SpinState::new(8, M, N, M);
        let clock_high = SpinState::new(0, M, N, M);

        assert_eq!(counter.count(), 0);

        // Each count requires: clock_low (prepare) → clock_high (capture rising edge)
        for i in 1..=5 {
            // Clock low - no capture, but reset edge detection
            counter.clock(&clock_low);
            assert_eq!(counter.count(), i - 1, "Before rising edge {}", i);
            
            // Clock high - rising edge captures
            counter.clock(&clock_high);
            assert_eq!(counter.count(), i, "After rising edge {}", i);
        }

        println!("✅ Counter works: counted to 5");
    }

    #[test]
    fn test_counter_overflow() {
        let mut counter = Counter::new(1, N, M);

        let clock_low = SpinState::new(8, M, N, M);
        let clock_high = SpinState::new(0, M, N, M);

        // Count through full cycle
        for i in 0..N {
            counter.clock(&clock_low);  // Prepare edge
            counter.clock(&clock_high); // Capture on rising edge
            
            let expected = (i + 1) % N;
            assert_eq!(counter.count(), expected, "At iteration {}", i);
        }

        assert_eq!(counter.count(), 0); // Wrapped around

        println!("✅ Counter overflow works");
    }

    #[test]
    fn test_state_machine() {
        // Simple state machine: IDLE(0) -> RUNNING(4) -> DONE(8)
        let mut fsm = StateMachine::new(1, 0, N, M);
        
        // Transitions: (from, input, to)
        fsm.add_transition(0, 1, 4); // IDLE + START -> RUNNING
        fsm.add_transition(4, 1, 8); // RUNNING + NEXT -> DONE
        fsm.add_transition(8, 0, 0); // DONE + RESET -> IDLE

        let clock_low = SpinState::new(8, M, N, M);
        let clock_high = SpinState::new(0, M, N, M);

        assert_eq!(fsm.state(), 0); // IDLE

        // Each transition requires low→high cycle
        // Apply START input
        fsm.clock(&clock_low, 1);
        fsm.clock(&clock_high, 1);
        assert_eq!(fsm.state(), 4); // RUNNING

        // Apply NEXT input
        fsm.clock(&clock_low, 1);
        fsm.clock(&clock_high, 1);
        assert_eq!(fsm.state(), 8); // DONE

        // Apply RESET input
        fsm.clock(&clock_low, 0);
        fsm.clock(&clock_high, 0);
        assert_eq!(fsm.state(), 0); // IDLE

        println!("✅ State machine works");
    }

    #[test]
    fn test_temporal_isolation() {
        // Verify that output never sees input mid-tick
        let mut reg = RegisterCell::new(1, SpinState::zero(N, M))
            .with_edge(ClockEdge::Rising);

        let clock_high = SpinState::new(0, M, N, M);

        // Set input
        reg.set_input(SpinState::new(7, M, N, M));

        // Before evolve, output should still be 0
        assert_eq!(reg.output().phase, 0);

        // Capture happens atomically
        reg.evolve(&clock_high);
        
        // Now output is 7
        assert_eq!(reg.output().phase, 7);

        println!("✅ Temporal isolation verified");
    }
}
