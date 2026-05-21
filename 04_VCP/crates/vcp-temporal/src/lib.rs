//! # vcp-temporal
//!
//! Temporal Proof Anchoring (TPA) for VCP v0.2.0 (Section 15).
//!
//! Binds verification proofs to verifiable time references via hash
//! chains and Timestamp Authority (TSA) signatures, preventing
//! backdating, reordering, and replay attacks.
//!
//! ## Components
//!
//! - **Anchor chain**: Hash-linked chain of temporal anchors with TSA timestamps.
//! - **Decay functions**: Trust decay over time (Step, Linear, Exponential).
//! - **Verification**: Chain integrity, TSA consensus, temporal ordering.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod anchor_chain;
pub mod decay;
pub mod verification;
