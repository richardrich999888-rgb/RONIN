//! # SPIN Computing Paradigm
//!
//! Reference implementation of RFC-SPIN-0001 and RFC-SPIN-0001.5.
//!
//! SPIN (Synchronized Phase Interaction Network) is a computing paradigm
//! where computation is performed through phase-aligned interactions of
//! rotational states, rather than instruction execution.
//!
//! ## Key Concepts
//!
//! - **Spin-State**: A quantized complex number with phase and amplitude
//! - **Spin-Cell**: An autonomous unit that stores and evolves spin-states
//! - **Spin-Lattice**: A collection of coupled spin-cells
//! - **Spin Ratio (γ)**: Phase difference that determines operations
//!
//! ## Core Principle
//!
//! Operations are not selected by opcodes. They are determined by the
//! phase relationship between interacting spin-states:
//!
//! ```text
//! γ(S₁, S₂) = (θ₁ - θ₂) mod 2π
//! ```
//!
//! This maps to one of 16 primitive operations in SPIN-16.
//!
//! ## Patent Notes
//!
//! Key novel mechanisms in this implementation:
//!
//! 1. **Phase-to-Operation Mapping**: Operation selection via spin ratio γ
//!    without opcode tables
//!
//! 2. **Threshold Gating**: Conditional execution via amplitude comparison
//!
//! 3. **Content-Addressable Retrieval**: Similarity search intrinsic to
//!    phase alignment
//!
//! 4. **Consensus via Convergence**: Distributed agreement without explicit
//!    message passing

#![warn(missing_docs)]
#![deny(unsafe_code)]

pub mod core;
pub mod encoding;
pub mod execution;

// Convenience re-exports at crate root
pub use core::{
    Operation, OperationError, SpinCell, SpinConfig, SpinLattice, SpinState, SpinState256,
    logical_and, logical_or, logical_not, logical_nand, logical_xor,
    spin_ratio, operation_from_states, execute, apply, is_aligned,
};
pub use execution::{Engine, EngineConfig, ExecutionResult};

/// Crate version (matches Cargo.toml)
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Check if a SPIN configuration supports all 16 operations.
///
/// Requires N ≥ 16 for full operation set.
pub fn supports_full_operations(config: SpinConfig) -> bool {
    config.resolution() >= 16
}

/// Check if a SPIN configuration supports negation and conjugation.
///
/// Requires even N.
pub fn supports_negation(config: SpinConfig) -> bool {
    config.resolution() % 2 == 0
}

#[cfg(test)]
mod integration_tests {
    use super::*;

    /// Test: Universality proof via NAND
    #[test]
    fn test_turing_completeness_via_nand() {
        let t = SpinState::unit(0, SpinConfig::Spin16);
        let f = SpinState::null(SpinConfig::Spin16);

        // NOT(A) = A NAND A
        let not_t = logical_nand(&t, &t).unwrap();
        let not_f = logical_nand(&f, &f).unwrap();
        assert!(not_t.is_null());
        assert!(not_f.is_unit());

        // AND(A,B) = NOT(A NAND B) = (A NAND B) NAND (A NAND B)
        let nand_tt = logical_nand(&t, &t).unwrap();
        let and_tt = logical_nand(&nand_tt, &nand_tt).unwrap();
        assert!(and_tt.is_unit());
    }

    /// Test: Phase-to-operation mapping
    #[test]
    fn test_phase_operation_mapping() {
        let config = SpinConfig::Spin16;

        for expected_gamma in 0..16u16 {
            let s1 = SpinState::new(expected_gamma, 16, config);
            let s2 = SpinState::new(0, 16, config);

            let op = operation_from_states(&s1, &s2).unwrap();
            assert_eq!(op.gamma() as u16, expected_gamma);
        }
    }

    /// Test: Content-addressable retrieval concept
    #[test]
    fn test_content_addressable_concept() {
        let config = SpinConfig::Spin16;

        let memory = vec![
            SpinState::new(2, 16, config),
            SpinState::new(8, 16, config),
            SpinState::new(14, 16, config),
            SpinState::new(3, 16, config),
        ];

        let query = SpinState::new(2, 16, config);
        let epsilon = 0.15;

        let matches: Vec<usize> = memory
            .iter()
            .enumerate()
            .filter(|(_, m)| is_aligned(&query, m, epsilon).unwrap_or(false))
            .map(|(i, _)| i)
            .collect();

        assert!(matches.contains(&0));
        assert!(matches.contains(&3));
        assert!(!matches.contains(&1));
        assert!(!matches.contains(&2));
    }
}
