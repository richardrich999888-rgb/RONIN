//! # Execution Engine
//!
//! Controls the evolution of SPIN lattices until termination.

use crate::core::{SpinLattice, operation_from_states, execute, Operation};
use thiserror::Error;

/// Errors during execution.
#[derive(Error, Debug)]
pub enum ExecutionError {
    #[error("Maximum ticks exceeded: {0}")]
    MaxTicksExceeded(usize),

    #[error("Lattice error: {0}")]
    LatticeError(String),

    #[error("Operation error: {0}")]
    OperationError(String),
}

/// Configuration for the execution engine.
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Maximum number of ticks before timeout
    pub max_ticks: usize,
    /// Minimum energy threshold (sum of amplitudes)
    pub energy_threshold: f64,
    /// Check for fixed point every N ticks
    pub fixed_point_check_interval: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            max_ticks: 10000,
            energy_threshold: 0.01,
            fixed_point_check_interval: 100,
        }
    }
}

impl EngineConfig {
    /// Create config with specific max ticks.
    pub fn with_max_ticks(max_ticks: usize) -> Self {
        Self {
            max_ticks,
            ..Default::default()
        }
    }
}

/// Statistics from execution.
#[derive(Debug, Clone)]
pub struct ExecutionStats {
    /// Number of ticks executed
    pub ticks: usize,
    /// Total operations executed
    pub operations_executed: usize,
    /// Whether execution reached fixed point
    pub fixed_point: bool,
    /// Whether a HALT operation was triggered
    pub halt_triggered: bool,
    /// Whether maximum ticks was reached
    pub timeout: bool,
}

/// Result of execution.
#[derive(Debug)]
pub struct ExecutionResult {
    /// Execution statistics
    pub stats: ExecutionStats,
}

/// Execution engine for SPIN lattices.
pub struct Engine {
    config: EngineConfig,
}

impl Engine {
    /// Create engine with default configuration.
    pub fn new() -> Self {
        Self {
            config: EngineConfig::default(),
        }
    }

    /// Create engine with custom configuration.
    pub fn with_config(config: EngineConfig) -> Self {
        Self { config }
    }

    /// Run lattice until termination.
    pub fn run(&self, lattice: &mut SpinLattice) -> Result<ExecutionResult, ExecutionError> {
        let mut stats = ExecutionStats {
            ticks: 0,
            operations_executed: 0,
            fixed_point: false,
            halt_triggered: false,
            timeout: false,
        };

        for tick in 0..self.config.max_ticks {
            stats.ticks = tick + 1;

            // Execute one tick
            let tick_result = self.execute_tick(lattice)?;

            stats.operations_executed += tick_result.operations;

            // Check termination conditions
            if tick_result.halt {
                stats.halt_triggered = true;
                break;
            }

            if !tick_result.state_changed {
                stats.fixed_point = true;
                break;
            }

            // Periodic fixed point check
            if tick % self.config.fixed_point_check_interval == 0 && lattice.is_fixed_point() {
                stats.fixed_point = true;
                break;
            }
        }

        if stats.ticks >= self.config.max_ticks {
            stats.timeout = true;
        }

        Ok(ExecutionResult { stats })
    }

    /// Execute one tick of evolution.
    fn execute_tick(&self, lattice: &mut SpinLattice) -> Result<TickResult, ExecutionError> {
        let mut operations = 0;
        let mut state_changed = false;
        let mut halt = false;

        // Snapshot current states
        let snapshot: Vec<_> = lattice
            .cell_ids()
            .iter()
            .map(|&id| (id, *lattice.get(id).unwrap().state()))
            .collect();

        // Process each cell
        for &cell_id in &lattice.cell_ids() {
            // Get cell data (clone to avoid borrow issues)
            let (current_state, alignment_threshold) = {
                let cell = lattice.get(cell_id).unwrap();
                (*cell.state(), cell.alignment_threshold())
            };

            // Get neighbors
            let neighbors = lattice.neighbors(cell_id).unwrap_or_default();

            for &neighbor_id in &neighbors {
                // Get neighbor's state from snapshot
                let neighbor_state = snapshot
                    .iter()
                    .find(|(id, _)| *id == neighbor_id)
                    .map(|(_, state)| state)
                    .unwrap();

                // Check alignment using the cloned values
                let phase_diff = (current_state.phase_radians() - neighbor_state.phase_radians()).abs();
                let two_pi = 2.0 * std::f64::consts::PI;
                let normalized_diff = (phase_diff / two_pi).min(1.0);
                let is_aligned = normalized_diff < alignment_threshold || normalized_diff > (1.0 - alignment_threshold);

                if !is_aligned {
                    continue;
                }

                // Determine operation from phase relationship
                let op = match operation_from_states(&current_state, neighbor_state) {
                    Ok(o) => o,
                    Err(_) => continue,
                };

                // Check for HALT
                if op == Operation::Halt {
                    halt = true;
                    continue;
                }

                // Execute operation
                let result = match execute(op, &current_state, neighbor_state) {
                    Ok(r) => r,
                    Err(_) => continue,
                };

                // Update cell if state changed
                if &result != &current_state {
                    let cell_mut = lattice.get_mut(cell_id).unwrap();
                    cell_mut.set_state(result);
                    state_changed = true;
                }

                operations += 1;
            }
        }

        Ok(TickResult {
            operations,
            state_changed,
            halt,
        })
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of a single tick.
struct TickResult {
    operations: usize,
    state_changed: bool,
    halt: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{SpinState, SpinConfig};

    #[test]
    fn test_engine_creation() {
        let engine = Engine::new();
        assert_eq!(engine.config.max_ticks, 10000);
    }

    #[test]
    fn test_empty_lattice() {
        let engine = Engine::new();
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);

        let result = engine.run(&mut lattice).unwrap();
        assert_eq!(result.stats.ticks, 1);
        assert!(result.stats.fixed_point);
    }

    #[test]
    fn test_single_cell() {
        let engine = Engine::new();
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);

        lattice.add_cell(SpinState::unit(0, SpinConfig::Spin16));

        let result = engine.run(&mut lattice).unwrap();
        assert!(result.stats.ticks > 0);
    }

    #[test]
    fn test_timeout() {
        let config = EngineConfig::with_max_ticks(10);
        let engine = Engine::with_config(config);
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);

        // Create oscillating system (won't converge quickly)
        let id1 = lattice.add_cell(SpinState::new(0, 16, SpinConfig::Spin16));
        let id2 = lattice.add_cell(SpinState::new(8, 16, SpinConfig::Spin16));
        lattice.connect(id1, id2).unwrap();

        let result = engine.run(&mut lattice).unwrap();
        assert!(result.stats.timeout || result.stats.fixed_point);
    }
}
