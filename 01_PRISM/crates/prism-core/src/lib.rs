//! PRISM Core — Pure domain logic for content provenance and verification.
//!
//! This crate implements the four PRISM mechanisms:
//! - **CAPE**: Content Attestation with Provenance Entropy
//! - **EACD**: Entropy-Anomaly Content Detection
//! - **MPCV**: Multi-Party Content Verification
//! - **AMIS**: Agent-Model Identity Signature
//!
//! Depends ONLY on `prism-types`. All external capabilities injected via trait objects (ports).

pub mod amis;
pub mod cape;
pub mod eacd;
pub mod entropy_math;
pub mod friction;
pub mod merkle;
pub mod mpcv;
pub mod ports;
pub mod quorum;
