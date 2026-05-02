//! PRISM Pipeline — End-to-end content verification system.
//!
//! Wires together all existing PRISM modules into a working pipeline:
//! - **Ingest**: Normalize content from files, bytes, or text
//! - **Attestation**: Generate CAPE Content Provenance Certificates
//! - **Anomaly**: EACD entropy-anomaly detection
//! - **Verification**: MPCV multi-party quorum verification
//! - **Pipeline**: Full end-to-end flow
//! - **API**: Minimal HTTP server

pub mod anomaly;
pub mod api;
pub mod attestation;
pub mod ingest;
pub mod integration_hooks;
pub mod pipeline;
pub mod verification;
