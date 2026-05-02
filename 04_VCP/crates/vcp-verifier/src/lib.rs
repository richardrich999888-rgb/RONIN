//! VCP Top-Level Verification Orchestrator.
//!
//! Dispatches to appropriate verification mechanisms per level,
//! negotiates verification levels between requesters and providers,
//! and coordinates the full verification pipeline.
//!
//! ## Architecture
//!
//! The orchestrator integrates:
//! - **Level negotiation**: `max(requester_min, governance) ≤ result ≤ provider_max`
//! - **Cumulative verification**: Higher levels subsume all lower levels
//! - **Fail-closed by default**: Missing proof data rejects verification
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod errors;
pub mod negotiation;
pub mod orchestrator;

pub use errors::VerifierError;
pub use negotiation::negotiate_level;
pub use orchestrator::{
    LevelResult, OrchestratorConfig, VCPOrchestrator, VerificationBundle, VerificationOutcome,
};
