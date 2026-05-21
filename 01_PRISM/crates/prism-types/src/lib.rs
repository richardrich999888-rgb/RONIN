//! PRISM Types — Shared data structures for the Provenance Registry for Integrity of Synthetic Media.
//!
//! This crate contains all type definitions used across PRISM subsystems.
//! It has ZERO external dependencies (RULE 7).

pub mod attestation;
pub mod certificate;
pub mod config;
pub mod content;
pub mod crypto;
pub mod entropy;
pub mod identity;
pub mod lineage;
pub mod verifier;
