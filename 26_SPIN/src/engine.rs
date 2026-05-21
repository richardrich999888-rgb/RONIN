//! SPIN Execution Engine
//! 
//! Implements the evolution cycle: cells interact with neighbors based on
//! phase relationships, operations execute automatically based on γ.
//! 
//! PATENT CLAIM: An execution method wherein computational operations are
//! triggered by phase alignment between rotational states, without explicit
//! instruction fetch or program counter.

use crate::lattice::SpinLattice;
use crate::operations::{apply, op_from_gamma, SpinOp};
use crate::spin_state::SpinState;

/// Result of a single evolution tick
#[derive(Debug, Clone)]
pub struct TickResult {
    /// Number of operations that executed
    pub operations_executed: usize,
    /// Whether any cell state changed
    pub state_changed: bool,
    /// Whether a HALT operation was triggered
    pub halted: bool,
}

/// Execute one tick of the SPIN evolution cycle
/// 
/// For each cell, checks alignment with neighbors and applies operations
/// determined by phase relationships.
/// 
/// PATENT CLAIM: Evolution cycle method wherein:
/// 1. Cell interactions are determined by local connectivity
/// 2. Operations are selected by spin ratio γ(S₁, S₂)
/// 3. No global coordination or instruction fetch occurs
pub fn tick(lattice: &mut SpinLattice) -> TickResult {
    // Snapshot current state (for consistency during tick)
    let snapshot: Vec<SpinState> = lattice.cells.iter()
        .map(|c| c.state)
        .collect();
    
    let mut operations_executed = 0;
    let mut state_changed = false;
    let mut halted = false;

    for (i, cell) in lattice.cells.iter_mut().enumerate() {
        let current_state = snapshot[i];
        
        for &nbr in &cell.neighbors.clone() {
            let neighbor_state = snapshot[nbr];
            
            // Compute spin ratio and derive operation
            let gamma = current_state.spin_ratio(&neighbor_state);
            let op = op_from_gamma(gamma);
            
            // Check for HALT
            if op == SpinOp::Halt {
                halted = true;
                continue;
            }
            
            // Check alignment (optional gating)
            if !current_state.is_aligned(&neighbor_state, cell.alignment_threshold) {
                continue; // Not aligned, skip interaction
            }
            
            // Apply operation
            let result = apply(op, current_state, neighbor_state);
            
            if result != cell.state {
                cell.state = result;
                state_changed = true;
            }
            
            operations_executed += 1;
        }
    }

    TickResult {
        operations_executed,
        state_changed,
        halted,
    }
}

/// Run evolution until termination condition
/// 
/// Termination occurs when:
/// - HALT operation executes
/// - No state changes (fixed point)
/// - Maximum ticks exceeded
pub fn evolve(lattice: &mut SpinLattice, max_ticks: usize) -> Vec<TickResult> {
    let mut results = Vec::with_capacity(max_ticks);
    
    for _ in 0..max_ticks {
        let result = tick(lattice);
        let should_stop = result.halted || !result.state_changed;
        results.push(result);
        
        if should_stop {
            break;
        }
    }
    
    results
}

/// Execute a single operation by arranging phase relationship
/// 
/// This is a convenience function for testing - it positions two states
/// such that their spin ratio produces the desired operation.
pub fn execute_op(op: SpinOp, a: SpinState, b: SpinState) -> SpinState {
    apply(op, a, b)
}

/// Execute a series of operations on a value
pub fn execute_sequence(initial: SpinState, ops: &[(SpinOp, SpinState)]) -> SpinState {
    let mut state = initial;
    for (op, operand) in ops {
        state = apply(*op, *operand, state);
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_tick() {
        let mut lattice = SpinLattice::new();
        let state = SpinState::unit(16, 16);
        lattice.add_cell(state);
        
        let result = tick(&mut lattice);
        
        assert_eq!(result.operations_executed, 0); // No neighbors
        assert!(!result.halted);
    }

    #[test]
    fn test_two_cell_interaction() {
        let mut lattice = SpinLattice::new();
        
        // Cell 0: phase 4 (will produce γ=4 = MESH when interacting with phase 0)
        let a = lattice.add_cell(SpinState::new(4, 16, 16, 16));
        // Cell 1: phase 0
        let b = lattice.add_cell(SpinState::new(0, 16, 16, 16));
        
        // Connect with high threshold so alignment always passes
        lattice.cells[a].alignment_threshold = 16;
        lattice.cells[b].alignment_threshold = 16;
        lattice.connect(a, b);
        
        let result = tick(&mut lattice);
        
        assert!(result.operations_executed > 0);
    }

    #[test]
    fn test_evolve_to_fixed_point() {
        let mut lattice = SpinLattice::create_fully_connected(16, 16, 3);
        
        // Set all to same state - should reach fixed point immediately
        for cell in &mut lattice.cells {
            cell.state = SpinState::unit(16, 16);
            cell.alignment_threshold = 16;
        }
        
        let results = evolve(&mut lattice, 100);
        
        // Should terminate before max ticks
        assert!(results.len() < 100);
    }
}
