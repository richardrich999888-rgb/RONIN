//! # vcp-checkpoint
//!
//! Checkpoint verification for the Verifiable Cognition Protocol (Section 8).
//!
//! Implements the Entropy-Bounded Execution Certificate (EBEC) system that
//! provides Level 2 (CheckpointVerified) assurance. A model execution is
//! broken into checkpoints, each with an entropy receipt and state commitment,
//! organized into a Merkle tree for efficient verification.
//!
//! ## Architecture
//!
//! - **Checkpoint**: A single snapshot of execution state with entropy receipt.
//! - **Merkle Tree**: Binary hash tree over checkpoint commitments for O(log n) proofs.
//! - **EBEC Verification**: 8-step algorithm (Section 8, VERIFY_CHECKPOINT_PROOF)
//!   checking monotonicity, entropy bounds, Merkle integrity, and state consistency.
//!
//! ## Fail-Closed
//!
//! All verification steps return explicit errors on failure. A single failed
//! step rejects the entire proof — there is no partial acceptance.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod checkpoint;
pub mod merkle;
pub mod ebec;
