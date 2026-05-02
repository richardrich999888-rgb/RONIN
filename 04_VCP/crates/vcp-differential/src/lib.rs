//! # vcp-differential
//!
//! Differential Verification Protocol (DVP) for VCP v0.2.0 (Section 17).
//!
//! DVP shifts from absolute verification ("did the agent produce exactly
//! this output?") to statistical verification ("does the agent's behavior
//! on repeated inputs match the expected distribution?").
//!
//! ## Key Insight
//!
//! Even though individual GPU runs are non-deterministic, the distribution
//! of outputs from the same model on the same input is tightly concentrated.
//! A substitute model produces a statistically distinguishable distribution,
//! detectable with high confidence after 5-10 re-executions.
//!
//! ## Statistical Metrics
//!
//! - **KL Divergence**: Measures distribution difference.
//! - **Spearman Rank Correlation**: Order-preserving similarity.
//! - **Canonical Deviation**: Maximum deviation in CAP units.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod challenge;
pub mod statistics;
pub mod verification;
