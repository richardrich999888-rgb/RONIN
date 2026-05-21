//! # vcp-escalation
//!
//! Adaptive Verification Escalation (AVE) for VCP v0.2.0 (Section 13).
//!
//! AVE automatically escalates the verification level when anomalies are
//! detected during lower-level verification. Instead of requiring a priori
//! selection of verification level, AVE allows the system to begin with
//! efficient verification and escalate only when necessary.
//!
//! ## Anomaly Indicators
//!
//! - Entropy deviation: per-step entropy outside expected bounds.
//! - Activation distribution shift: CognoPrint distance above threshold.
//! - Timing anomaly: execution time inconsistent with model complexity.
//! - Checkpoint inconsistency: state hash mismatch on spot-check.
//! - Temporal anchor failure: anchor verification fails.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod anomaly;
pub mod escalation;
pub mod graded;
