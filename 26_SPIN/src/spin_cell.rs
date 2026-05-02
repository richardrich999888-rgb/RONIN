//! Spin Cell - The atomic execution unit
//! 
//! A spin-cell is an autonomous computational unit that stores and evolves
//! one or more spin-states. Cells are connected in a lattice and interact
//! via local phase relationships.

use crate::spin_state::SpinState;

/// Atomic execution unit in the SPIN lattice
#[derive(Clone, Debug)]
pub struct SpinCell {
    /// Unique identifier for this cell
    pub id: u64,
    /// Current spin-state
    pub state: SpinState,
    /// Indices of neighboring cells in the lattice
    pub neighbors: Vec<usize>,
    /// Alignment threshold (ε in phase steps)
    pub alignment_threshold: u16,
    /// Evolution rate coefficient (α)
    pub evolution_rate: f64,
    /// Coupling strength coefficient (β)
    pub coupling_strength: f64,
}

impl SpinCell {
    /// Create a new spin-cell with default parameters
    pub fn new(id: u64, state: SpinState) -> Self {
        Self {
            id,
            state,
            neighbors: Vec::new(),
            alignment_threshold: 1,
            evolution_rate: 1.0,
            coupling_strength: 1.0,
        }
    }

    /// Create a spin-cell with specified neighbors
    pub fn with_neighbors(id: u64, state: SpinState, neighbors: Vec<usize>) -> Self {
        Self {
            id,
            state,
            neighbors,
            alignment_threshold: 1,
            evolution_rate: 1.0,
            coupling_strength: 1.0,
        }
    }

    /// Set alignment threshold
    pub fn with_threshold(mut self, threshold: u16) -> Self {
        self.alignment_threshold = threshold;
        self
    }

    /// Set evolution parameters
    pub fn with_evolution_params(mut self, alpha: f64, beta: f64) -> Self {
        self.evolution_rate = alpha;
        self.coupling_strength = beta;
        self
    }

    /// Add a neighbor by lattice index
    pub fn add_neighbor(&mut self, neighbor_idx: usize) {
        if !self.neighbors.contains(&neighbor_idx) {
            self.neighbors.push(neighbor_idx);
        }
    }

    /// Check if this cell is aligned with another spin-state
    pub fn is_aligned_with(&self, other: &SpinState) -> bool {
        self.state.is_aligned(other, self.alignment_threshold)
    }

    /// Check if this cell has halted (reached terminal state)
    pub fn is_halted(&self) -> bool {
        self.state.is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cell_creation() {
        let state = SpinState::new(5, 16, 16, 16);
        let cell = SpinCell::new(42, state);
        
        assert_eq!(cell.id, 42);
        assert_eq!(cell.state.phase, 5);
        assert!(cell.neighbors.is_empty());
    }

    #[test]
    fn test_cell_neighbors() {
        let state = SpinState::unit(16, 16);
        let cell = SpinCell::with_neighbors(1, state, vec![0, 2, 3]);
        
        assert_eq!(cell.neighbors.len(), 3);
        assert!(cell.neighbors.contains(&2));
    }
}
