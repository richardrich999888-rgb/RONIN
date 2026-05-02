//! SPIN Multi-Lattice Bridge
//!
//! Implements Distributed State Agreement via Local Phase Coherence (Patent Family C).
//! Enables cross-region or multi-machine synchronization without message-based consensus.

use crate::spin_state::SpinState;
use crate::lattice::SpinLattice;

/// A bridge message representing a state update from a remote lattice
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LatticeUpdate {
    pub cell_id: usize,
    pub state: SpinState,
    pub source_id: String, // Node identifier
}

/// The Bridge manages synchronization between local and remote lattices
pub struct LatticeBridge {
    pub node_id: String,
    pub coherence_threshold: u16, // τ from Family C
    pub convergence_rate: f32,    // How fast to adjust local phase
}

impl LatticeBridge {
    pub fn new(node_id: &str, threshold: u16) -> Self {
        Self {
            node_id: node_id.to_string(),
            coherence_threshold: threshold,
            convergence_rate: 0.1, // Default 10% step toward remote
        }
    }

    /// Process an incoming update from a remote node
    /// Returns true if the update was accepted based on phase coherence
    pub fn process_update(&self, lattice: &mut SpinLattice, update: LatticeUpdate) -> bool {
        if update.cell_id >= lattice.cells.len() {
            return false;
        }

        let local_cell = &mut lattice.cells[update.cell_id];
        let local_phase = local_cell.state.phase;
        let remote_phase = update.state.phase;
        let n = local_cell.state.n;

        // Circular Phase Distance
        let diff = if local_phase > remote_phase {
            local_phase - remote_phase
        } else {
            remote_phase - local_phase
        };
        let dist = diff.min(n - diff);

        // COHERENCE PREDICATE (Patent Family C, Claim 1)
        if dist <= self.coherence_threshold {
            // ACCEPTED: Adjust local phase toward remote (Coherent Convergence)
            if local_phase != remote_phase {
                // Determine direction of adjustment (shortest path around circle)
                let move_forward = (remote_phase > local_phase && (remote_phase - local_phase) <= n/2) ||
                                 (local_phase > remote_phase && (local_phase - remote_phase) > n/2);
                
                let step = ((dist as f32 * self.convergence_rate).max(1.0)) as u16;
                
                if move_forward {
                    local_cell.state.phase = (local_phase + step) % n;
                } else {
                    local_cell.state.phase = (local_phase + n - step) % n;
                }
            }
            // Sync amplitude directly
            local_cell.state.amplitude = update.state.amplitude;
            true
        } else {
            // REJECTED: Incoherent state (Byzantine or Partitioned)
            false
        }
    }

    /// Create an update from a local cell to send to the bridge
    pub fn create_update(&self, lattice: &SpinLattice, cell_id: usize) -> Option<LatticeUpdate> {
        if cell_id < lattice.cells.len() {
            Some(LatticeUpdate {
                cell_id,
                state: lattice.cells[cell_id].state.clone(),
                source_id: self.node_id.clone(),
            })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_bridge_coherence_acceptance() {
        let mut lattice = SpinLattice::new();
        lattice.add_cell(SpinState::new(100, 256, 256, 256));
        
        let bridge = LatticeBridge::new("node-1", 10);
        
        // Coherent update (dist 5 <= 10)
        let update = LatticeUpdate {
            cell_id: 0,
            state: SpinState::new(105, 256, 256, 256),
            source_id: "node-2".to_string(),
        };
        
        assert!(bridge.process_update(&mut lattice, update));
        assert!(lattice.cells[0].state.phase > 100); // Adjusted toward 105
    }
    
    #[test]
    fn test_bridge_coherence_rejection() {
        let mut lattice = SpinLattice::new();
        lattice.add_cell(SpinState::new(100, 256, 256, 256));
        
        let bridge = LatticeBridge::new("node-1", 10);
        
        // Incoherent update (dist 50 > 10)
        let update = LatticeUpdate {
            cell_id: 0,
            state: SpinState::new(150, 256, 256, 256),
            source_id: "node-2".to_string(),
        };
        
        assert!(!bridge.process_update(&mut lattice, update));
        assert_eq!(lattice.cells[0].state.phase, 100); // Unchanged
    }
}
