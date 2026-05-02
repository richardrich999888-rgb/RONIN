//! # vcp-cognoprint
//!
//! CognoPrint: AI model fingerprinting for the Verifiable Cognition Protocol (Section 7).
//!
//! CognoPrint creates a probabilistic identity for an AI model by probing it with
//! structured inputs and recording activation-level responses. The resulting fingerprint
//! can later be challenged to verify that the same model (or a statistically equivalent
//! one) is still in use.
//!
//! ## Architecture
//!
//! - **Registration**: Probe the model with `num_probes` inputs, collect responses,
//!   compute mean vector and covariance matrix.
//! - **Challenge**: Select a random subset of probes, issue them to the claimed model.
//! - **Verification**: Compute Mahalanobis distance between challenge responses and
//!   the registered fingerprint. Accept if distance < threshold.
//!
//! ## Fail-Closed
//!
//! All verification functions return `Err` on invalid inputs and `false` on
//! distance threshold violations — never silently accept.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod fingerprint;
pub mod challenge;
pub mod mahalanobis;
pub mod verification;
