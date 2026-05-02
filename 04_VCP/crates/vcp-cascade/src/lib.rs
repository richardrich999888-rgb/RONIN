//! # vcp-cascade
//!
//! Cascaded Verification Algebra (CVA) for VCP v0.2.0 (Section 14).
//!
//! Defines formal composition rules for verification proofs across
//! multi-agent delegation chains.
//!
//! ## Three Operations
//!
//! 1. **Compose** (sequential delegation): `min(L1, L2)` — weakest-link semantics.
//! 2. **Conjoin** (parallel verification): `max(L1, L2)` — independent strengthening.
//! 3. **Weaken** (downgrade): `L → L'` where `L' ≤ L`.
//!
//! ## Security Property (Cascade Preservation)
//!
//! Trust cannot be amplified through delegation. An adversary controlling
//! a single agent in a chain cannot elevate the composite trust above the
//! weakest honestly-verified hop.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod algebra;
pub mod cascade;
pub mod hop;
