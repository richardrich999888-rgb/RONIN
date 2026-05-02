//! # aiqbft-types
//!
//! Shared type definitions for the AI-QBFT Byzantine Fault Tolerant consensus protocol.
//!
//! This crate contains ONLY data structures and type aliases. No business logic.
//! No external dependencies. All types derive standard traits for equality,
//! cloning, and debug output.
//!
//! ## Module Organization
//!
//! - [`crypto`] — Cryptographic primitives: keys, signatures, VRF outputs/proofs.
//! - [`validator`] — Validator identity, committee membership, validator sets.
//! - [`reputation`] — Reputation scores and epoch snapshots.
//! - [`mode`] — Consensus mode (AI_AUGMENTED / SAFE), attestation certificates.
//! - [`vaic`] — Verifiable AI Influence Certificate structure.
//! - [`consensus`] — Consensus messages: PrePrepare, Prepare, Commit, ViewChange.
//! - [`block`] — Block and BlockHeader structures.
//! - [`config`] — ConsensusConfig with Safety (S) and Liveness (L) parameter separation.

pub mod block;
pub mod config;
pub mod consensus;
pub mod crypto;
pub mod mode;
pub mod reputation;
pub mod vaic;
pub mod validator;
