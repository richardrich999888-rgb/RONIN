//! # aiqbft-core
//!
//! Pure domain logic for the AI-QBFT Byzantine Fault Tolerant consensus protocol.
//!
//! **RULE 7**: This crate has ZERO external dependencies beyond `aiqbft-types`.
//! No tokio, no serde, no crypto libraries. All external capabilities
//! (cryptography, networking, storage) are accessed through trait objects
//! defined in [`ports`].
//!
//! ## Modules
//!
//! - [`ports`] — Trait definitions (hexagonal architecture ports).
//! - [`leader_selection`] — EBAI: Entropy-Bounded AI Influence algorithm.
//! - [`quorum`] — Quorum logic: 2f+1 threshold, vote collection, deduplication.
//! - [`safety`] — Safety rules enforcing SLST S-parameters.
//! - [`state_machine`] — 7-state BFT state machine with transition guards.
//! - [`vaic_generator`] — VAIC certificate generation.
//! - [`vaic_verifier`] — VAIC certificate verification.
//! - [`mode_manager`] — DMC dual-mode consensus state machine.

pub mod leader_selection;
pub mod mode_manager;
pub mod ports;
pub mod quorum;
pub mod safety;
pub mod state_machine;
pub mod vaic_generator;
pub mod vaic_verifier;
