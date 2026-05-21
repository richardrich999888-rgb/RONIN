//! # Spin Cell
//!
//! An autonomous computational unit that stores and evolves spin-states.

use super::spin_state::{SpinConfig, SpinState};

/// Unique identifier for a cell within a lattice.
pub type CellId = u64;

/// Autonomous execution unit in the SPIN lattice.
///
/// A spin-cell stores a spin-state and metadata for evolution.
#[derive(Clone, Debug)]
pub struct SpinCell {
    /// Unique identifier
    id: CellId,
    /// Current spin-state
    state: SpinState,
    /// Alignment threshold (ε in phase steps, normalized [0,1])
    alignment_threshold: f64,
    /// Evolution rate coefficient (α)
    evolution_rate: f64,
    /// Coupling strength coefficient (β)
    coupling_strength: f64,
}

impl SpinCell {
    /// Create a new spin-cell with default parameters.
    pub fn new(id: CellId, state: SpinState) -> Self {
        Self {
            id,
            state,
            alignment_threshold: 0.1, // ~10% tolerance
            evolution_rate: 1.0,
            coupling_strength: 1.0,
        }
    }

    /// Get the cell's unique ID.
    #[inline]
    pub const fn id(&self) -> CellId {
        self.id
    }

    /// Get the current spin-state.
    #[inline]
    pub const fn state(&self) -> &SpinState {
        &self.state
    }

    /// Get a mutable reference to the spin-state.
    #[inline]
    pub fn state_mut(&mut self) -> &mut SpinState {
        &mut self.state
    }

    /// Set the spin-state.
    #[inline]
    pub fn set_state(&mut self, state: SpinState) {
        self.state = state;
    }

    /// Get the alignment threshold.
    #[inline]
    pub const fn alignment_threshold(&self) -> f64 {
        self.alignment_threshold
    }

    /// Set the alignment threshold.
    pub fn set_alignment_threshold(&mut self, threshold: f64) {
        self.alignment_threshold = threshold.clamp(0.0, 1.0);
    }

    /// Get the evolution rate.
    #[inline]
    pub const fn evolution_rate(&self) -> f64 {
        self.evolution_rate
    }

    /// Set the evolution rate.
    pub fn set_evolution_rate(&mut self, rate: f64) {
        self.evolution_rate = rate.max(0.0);
    }

    /// Get the coupling strength.
    #[inline]
    pub const fn coupling_strength(&self) -> f64 {
        self.coupling_strength
    }

    /// Set the coupling strength.
    pub fn set_coupling_strength(&mut self, strength: f64) {
        self.coupling_strength = strength.max(0.0);
    }

    /// Check if this cell is aligned with a given spin-state.
    pub fn is_aligned_with(&self, other: &SpinState) -> bool {
        if !self.state.is_compatible(other) {
            return false;
        }

        let phase_diff = self.state.phase_radians() - other.phase_radians();
        let normalized_diff = (phase_diff.abs() / (2.0 * std::f64::consts::PI)).min(1.0);

        normalized_diff < self.alignment_threshold
            || normalized_diff > (1.0 - self.alignment_threshold)
    }

    /// Check if this cell has halted (NULL state).
    #[inline]
    pub fn is_halted(&self) -> bool {
        self.state.is_null()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cell_creation() {
        let state = SpinState::new(5, 16, SpinConfig::Spin16);
        let cell = SpinCell::new(42, state);

        assert_eq!(cell.id(), 42);
        assert_eq!(cell.state().phase_index(), 5);
    }

    #[test]
    fn test_alignment_check() {
        let state1 = SpinState::new(0, 16, SpinConfig::Spin16);
        let state2 = SpinState::new(1, 16, SpinConfig::Spin16);
        let state3 = SpinState::new(8, 16, SpinConfig::Spin16);

        let cell = SpinCell::new(1, state1);

        assert!(cell.is_aligned_with(&state1)); // Exactly aligned
        assert!(cell.is_aligned_with(&state2)); // Close
        assert!(!cell.is_aligned_with(&state3)); // Opposite phase
    }

    #[test]
    fn test_threshold_adjustment() {
        let mut cell = SpinCell::new(1, SpinState::null(SpinConfig::Spin16));

        cell.set_alignment_threshold(0.5);
        assert_eq!(cell.alignment_threshold(), 0.5);

        // Clamping test
        cell.set_alignment_threshold(1.5);
        assert_eq!(cell.alignment_threshold(), 1.0);
    }
}
