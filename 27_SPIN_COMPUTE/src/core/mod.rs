//! # Core Module
//!
//! Fundamental types and operations for SPIN computing.

mod spin_state;
mod operations;
mod spin_cell;
mod lattice;

pub use spin_state::{SpinState, SpinState256, SpinConfig};
pub use operations::{
    Operation, OperationError, 
    spin_ratio, operation_from_states, execute, apply,
    logical_and, logical_or, logical_not, logical_nand, logical_xor,
};
pub use spin_cell::SpinCell;
pub use lattice::{SpinLattice, LatticeError, is_aligned};
