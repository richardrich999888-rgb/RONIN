//! # Spin Lattice
//!
//! Collection of coupled spin-cells forming a computational topology.

use super::spin_cell::{CellId, SpinCell};
use super::spin_state::{SpinConfig, SpinState};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

/// Errors that can occur during lattice operations.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum LatticeError {
    #[error("Cell not found: {0}")]
    CellNotFound(CellId),

    #[error("Cells already connected: {0} <-> {1}")]
    AlreadyConnected(CellId, CellId),

    #[error("Incompatible configurations")]
    IncompatibleConfig,
}

/// Check if two spin-states are aligned within a tolerance.
pub fn is_aligned(s1: &SpinState, s2: &SpinState, epsilon: f64) -> Result<bool, LatticeError> {
    if !s1.is_compatible(s2) {
        return Err(LatticeError::IncompatibleConfig);
    }

    let phase_diff = (s1.phase_radians() - s2.phase_radians()).abs();
    let two_pi = 2.0 * std::f64::consts::PI;
    let normalized_diff = (phase_diff / two_pi).min(1.0);

    Ok(normalized_diff < epsilon || normalized_diff > (1.0 - epsilon))
}

/// Collection of coupled spin-cells.
pub struct SpinLattice {
    /// Configuration for all cells
    config: SpinConfig,
    /// All cells in the lattice
    cells: HashMap<CellId, SpinCell>,
    /// Adjacency list: cell_id -> set of neighbor IDs
    connections: HashMap<CellId, HashSet<CellId>>,
    /// Next cell ID to assign
    next_id: CellId,
}

impl SpinLattice {
    /// Create an empty lattice with specified configuration.
    pub fn new(config: SpinConfig) -> Self {
        Self {
            config,
            cells: HashMap::new(),
            connections: HashMap::new(),
            next_id: 0,
        }
    }

    /// Get the lattice configuration.
    #[inline]
    pub const fn config(&self) -> SpinConfig {
        self.config
    }

    /// Add a cell to the lattice, returns its ID.
    pub fn add_cell(&mut self, state: SpinState) -> CellId {
        let id = self.next_id;
        self.next_id += 1;

        let cell = SpinCell::new(id, state);
        self.cells.insert(id, cell);
        self.connections.insert(id, HashSet::new());

        id
    }

    /// Get a cell by ID.
    pub fn get(&self, id: CellId) -> Result<&SpinCell, LatticeError> {
        self.cells.get(&id).ok_or(LatticeError::CellNotFound(id))
    }

    /// Get a mutable cell by ID.
    pub fn get_mut(&mut self, id: CellId) -> Result<&mut SpinCell, LatticeError> {
        self.cells
            .get_mut(&id)
            .ok_or(LatticeError::CellNotFound(id))
    }

    /// Connect two cells bidirectionally.
    pub fn connect(&mut self, a: CellId, b: CellId) -> Result<(), LatticeError> {
        if !self.cells.contains_key(&a) {
            return Err(LatticeError::CellNotFound(a));
        }
        if !self.cells.contains_key(&b) {
            return Err(LatticeError::CellNotFound(b));
        }

        // Add both directions
        self.connections.entry(a).or_default().insert(b);
        self.connections.entry(b).or_default().insert(a);

        Ok(())
    }

    /// Connect a list of cells in a ring topology.
    pub fn connect_ring(&mut self, ids: &[CellId]) -> Result<(), LatticeError> {
        if ids.len() < 2 {
            return Ok(());
        }

        // Connect each to next
        for i in 0..ids.len() - 1 {
            self.connect(ids[i], ids[i + 1])?;
        }

        // Close the ring
        self.connect(ids[ids.len() - 1], ids[0])?;

        Ok(())
    }

    /// Get neighbors of a cell.
    pub fn neighbors(&self, id: CellId) -> Result<Vec<CellId>, LatticeError> {
        self.connections
            .get(&id)
            .map(|set| set.iter().copied().collect())
            .ok_or(LatticeError::CellNotFound(id))
    }

    /// Get all cell IDs.
    pub fn cell_ids(&self) -> Vec<CellId> {
        self.cells.keys().copied().collect()
    }

    /// Get number of cells.
    #[inline]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    /// Check if lattice is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// Check if all cells have reached a fixed point.
    pub fn is_fixed_point(&self) -> bool {
        if self.cells.is_empty() {
            return true;
        }

        // Simple heuristic: all cells have same state or are null
        let first_state = self.cells.values().next().unwrap().state();

        self.cells
            .values()
            .all(|c| c.state() == first_state || c.state().is_null())
    }

    /// Check if any cell has halted.
    pub fn has_halted_cell(&self) -> bool {
        self.cells.values().any(|c| c.is_halted())
    }

    /// Get all phase indices (for visualization).
    pub fn phases(&self) -> Vec<u16> {
        self.cells
            .values()
            .map(|c| c.state().phase_index())
            .collect()
    }

    /// Get all amplitude indices (for visualization).
    pub fn amplitudes(&self) -> Vec<u16> {
        self.cells
            .values()
            .map(|c| c.state().amplitude_index())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lattice_creation() {
        let lattice = SpinLattice::new(SpinConfig::Spin16);
        assert_eq!(lattice.len(), 0);
        assert!(lattice.is_empty());
    }

    #[test]
    fn test_add_cell() {
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);
        let state = SpinState::unit(0, SpinConfig::Spin16);

        let id = lattice.add_cell(state);
        assert_eq!(id, 0);
        assert_eq!(lattice.len(), 1);

        let cell = lattice.get(id).unwrap();
        assert_eq!(cell.state(), &state);
    }

    #[test]
    fn test_connect_cells() {
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);

        let id1 = lattice.add_cell(SpinState::null(SpinConfig::Spin16));
        let id2 = lattice.add_cell(SpinState::unit(0, SpinConfig::Spin16));

        lattice.connect(id1, id2).unwrap();

        let neighbors1 = lattice.neighbors(id1).unwrap();
        let neighbors2 = lattice.neighbors(id2).unwrap();

        assert!(neighbors1.contains(&id2));
        assert!(neighbors2.contains(&id1));
    }

    #[test]
    fn test_ring_topology() {
        let mut lattice = SpinLattice::new(SpinConfig::Spin16);

        let ids: Vec<_> = (0..4)
            .map(|_| lattice.add_cell(SpinState::null(SpinConfig::Spin16)))
            .collect();

        lattice.connect_ring(&ids).unwrap();

        // Check that first is connected to last (ring closure)
        let neighbors0 = lattice.neighbors(ids[0]).unwrap();
        assert!(neighbors0.contains(&ids[3]));
    }

    #[test]
    fn test_is_aligned() {
        let s1 = SpinState::new(0, 16, SpinConfig::Spin16);
        let s2 = SpinState::new(1, 16, SpinConfig::Spin16);
        let s3 = SpinState::new(8, 16, SpinConfig::Spin16);

        assert!(is_aligned(&s1, &s1, 0.1).unwrap()); // Exact
        assert!(is_aligned(&s1, &s2, 0.1).unwrap()); // Close
        assert!(!is_aligned(&s1, &s3, 0.1).unwrap()); // Opposite
    }
}
