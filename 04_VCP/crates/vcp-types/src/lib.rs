//! # vcp-types
//!
//! Core type definitions for the Verifiable Cognition Protocol (VCP) v0.2.0.
//!
//! This crate has **zero** external runtime dependencies beyond `thiserror`.
//! All types use private fields with validating constructors to enforce invariants.
//!
//! ## Design Principles
//!
//! - Newtypes for all identifiers (no raw byte arrays in public APIs).
//! - No `Default` implementations — all values must be explicitly constructed.
//! - `Eq + Hash` for all identifier types; `PartialOrd + Ord` where semantically meaningful.
//! - Fail-closed: invalid inputs produce `Err`, never silently degrade.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod attestation;
pub mod canonical_float;
pub mod config;
pub mod entropy;
pub mod errors;
pub mod identifiers;
pub mod temporal;
pub mod verification_level;
