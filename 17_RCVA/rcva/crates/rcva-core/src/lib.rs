//! RCVA Core Engine (Phase 1).
//!
//! Scope:
//! - Derivation DAG model
//! - Deterministic ancestor closure commitment
//! - Revocation snapshot commitment
//! - Disjointness verification via ordered-Merkle proofs

pub mod dag;
pub mod hash;
pub mod merkle;
pub mod snapshot;
pub mod verify;

pub use dag::{DerivationDag, NodeIssuanceWitness};
pub use merkle::{MembershipProof, NeighborWitness, NonMembershipProof, OrderedMerkleTree};
pub use snapshot::{RevocationSnapshotBuilder, RevocationSnapshotWitness};
pub use verify::{RcvaVerificationStats, RcvaVerifier};
