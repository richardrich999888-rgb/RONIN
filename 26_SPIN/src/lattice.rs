//! Spin Lattice - Collection of coupled spin-cells
//! 
//! A spin-lattice is a collection of spin-cells coupled via local interaction
//! rules. The lattice defines the topology of computation.

use crate::spin_cell::SpinCell;
use crate::spin_state::SpinState;

/// Collection of coupled spin-cells
#[derive(Clone, Debug)]
pub struct SpinLattice {
    /// All cells in the lattice
    pub cells: Vec<SpinCell>,
    /// Next cell ID to assign
    next_id: u64,
}

impl SpinLattice {
    /// Create an empty lattice
    pub fn new() -> Self {
        Self {
            cells: Vec::new(),
            next_id: 0,
        }
    }

    /// Create a lattice with specified capacity
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            cells: Vec::with_capacity(capacity),
            next_id: 0,
        }
    }

    /// Add a cell to the lattice, returns its index
    pub fn add_cell(&mut self, state: SpinState) -> usize {
        let cell = SpinCell::new(self.next_id, state);
        self.next_id += 1;
        let idx = self.cells.len();
        self.cells.push(cell);
        idx
    }

    /// Add a cell with pre-configured neighbors
    pub fn add_cell_with_neighbors(&mut self, state: SpinState, neighbors: Vec<usize>) -> usize {
        let cell = SpinCell::with_neighbors(self.next_id, state, neighbors);
        self.next_id += 1;
        let idx = self.cells.len();
        self.cells.push(cell);
        idx
    }

    /// Connect two cells bidirectionally
    pub fn connect(&mut self, a: usize, b: usize) {
        self.cells[a].add_neighbor(b);
        self.cells[b].add_neighbor(a);
    }

    /// Connect cell a to cell b (unidirectional)
    pub fn connect_directed(&mut self, from: usize, to: usize) {
        self.cells[from].add_neighbor(to);
    }

    /// Get number of cells
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Check if lattice is empty
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Get cell state by index
    pub fn get_state(&self, idx: usize) -> SpinState {
        self.cells[idx].state
    }

    /// Set cell state by index
    pub fn set_state(&mut self, idx: usize, state: SpinState) {
        self.cells[idx].state = state;
    }

    /// Check if all cells have reached fixed point (no changes possible)
    pub fn is_fixed_point(&self) -> bool {
        // A lattice is at fixed point if all aligned pairs would produce identity
        // Simplified: check if all cells are null or identical
        if self.cells.is_empty() {
            return true;
        }
        
        let first = self.cells[0].state;
        self.cells.iter().all(|c| c.state == first || c.state.is_null())
    }

    /// Check if any cell has halted
    pub fn has_halted_cell(&self) -> bool {
        self.cells.iter().any(|c| c.is_halted())
    }

    /// Get all phases as a vector (for visualization)
    pub fn phases(&self) -> Vec<u16> {
        self.cells.iter().map(|c| c.state.phase).collect()
    }

    /// Get all amplitudes as a vector (for visualization)
    pub fn amplitudes(&self) -> Vec<u16> {
        self.cells.iter().map(|c| c.state.amplitude).collect()
    }

    /// Create a linear chain lattice (each cell connected to next)
    pub fn create_chain(n: u16, m: u16, count: usize) -> Self {
        let mut lattice = Self::with_capacity(count);
        
        for _i in 0..count {
            let state = SpinState::zero(n, m);
            lattice.add_cell(state);
        }
        
        for i in 0..count.saturating_sub(1) {
            lattice.connect(i, i + 1);
        }
        
        lattice
    }

    /// Create a ring lattice (chain with ends connected)
    pub fn create_ring(n: u16, m: u16, count: usize) -> Self {
        let mut lattice = Self::create_chain(n, m, count);
        
        if count > 1 {
            lattice.connect(count - 1, 0);
        }
        
        lattice
    }

    /// Create a fully connected lattice (all cells connected to all others)
    pub fn create_fully_connected(n: u16, m: u16, count: usize) -> Self {
        let mut lattice = Self::with_capacity(count);
        
        for _ in 0..count {
            let state = SpinState::zero(n, m);
            lattice.add_cell(state);
        }
        
        for i in 0..count {
            for j in (i + 1)..count {
                lattice.connect(i, j);
            }
        }
        
        lattice
    }
}

impl Default for SpinLattice {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lattice_creation() {
        let mut lattice = SpinLattice::new();
        let idx = lattice.add_cell(SpinState::unit(16, 16));
        
        assert_eq!(idx, 0);
        assert_eq!(lattice.len(), 1);
    }

    #[test]
    fn test_lattice_connection() {
        let mut lattice = SpinLattice::new();
        let a = lattice.add_cell(SpinState::unit(16, 16));
        let b = lattice.add_cell(SpinState::unit(16, 16));
        
        lattice.connect(a, b);
        
        assert!(lattice.cells[a].neighbors.contains(&b));
        assert!(lattice.cells[b].neighbors.contains(&a));
    }

    #[test]
    fn test_ring_lattice() {
        let lattice = SpinLattice::create_ring(16, 16, 4);
        
        assert_eq!(lattice.len(), 4);
        assert!(lattice.cells[0].neighbors.contains(&3)); // Ring closure
    }
}
