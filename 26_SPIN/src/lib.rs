//! SPIN Computing Engine
//! 
//! Reference implementation of RFC-SPIN-0001 and RFC-SPIN-0001.5
//! 
//! SPIN is a computing paradigm in which information, execution, and verification
//! are represented as rotational states (spin-states). Unlike classical systems
//! that rely on instruction execution, SPIN performs computation through phase
//! alignment and interaction of spin-states.
//! 
//! Copyright © 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED
//! Patent Pending

pub mod spin_state;
pub mod operations;
pub mod spin_cell;
pub mod lattice;
pub mod engine;
pub mod register;
pub mod spinlang;
pub mod spinvq;
pub mod invariants;
pub mod hardware_sim;
pub mod bridge;
#[cfg(feature = "python")]
pub mod python_bindings;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use spin_state::SpinState;
pub use operations::{SpinOp, op_from_gamma, apply};
pub use spin_cell::SpinCell;
pub use lattice::SpinLattice;
pub use engine::{tick, evolve};
pub use register::{RegisterCell, CellType, ClockEdge, DFlipFlop, Counter, StateMachine};
pub use spinvq::{SpinVQCode, SpinVQIndex, PQCodebook};
pub use bridge::{LatticeBridge, LatticeUpdate};

