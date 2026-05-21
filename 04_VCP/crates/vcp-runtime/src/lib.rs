//! # vcp-runtime
//!
//! Production cognition verification runtime for VCP.
//!
//! Provides execution trace capture, deterministic replay, divergence
//! detection, cryptographic proof generation, and verification pipeline.
//!
//! ## Modules
//!
//! - [`trace`]: Execution trace capture and data types.
//! - [`envelope`]: Deterministic execution envelope.
//! - [`replay`]: Replay engine for trace re-execution.
//! - [`divergence`]: Step-level divergence detection.
//! - [`proof`]: Merkle + Ed25519 proof generation.
//! - [`verify`]: Proof verification engine.
//! - [`pipeline`]: Full verification pipeline orchestrator.
//! - [`hooks`]: Integration trait stubs for PRISM, AI-QBFT, AIP.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

#![forbid(unsafe_code)]

pub mod trace;
pub mod envelope;
pub mod replay;
pub mod divergence;
pub mod proof;
pub mod verify;
pub mod pipeline;
pub mod hooks;
pub mod bridge;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod extended_tests;
