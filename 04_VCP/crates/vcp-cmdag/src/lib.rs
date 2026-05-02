//! # vcp-cmdag
//!
//! Cognitive Merkle DAG (CMDAG) for the Verifiable Cognition Protocol (Section 9).
//!
//! The CMDAG is a directed acyclic graph where each node represents a verified
//! computation step and edges represent data dependencies. The DAG structure
//! enables efficient verification of complex multi-step computations while
//! preserving causal ordering.
//!
//! ## Architecture
//!
//! - **Nodes**: Each node has a type (Input, Computation, Output, Aggregation),
//!   a verification level, and a content-addressed ID.
//! - **Edges**: Typed edges (DataFlow, Control, Verification) link producers to consumers.
//! - **Root computation**: The DAG root is computed by hashing all sink nodes
//!   (nodes with no outgoing edges).
//! - **Verification**: Traverse from sinks to sources, checking each node's
//!   commitment and verification level.
//!
//! ## Fail-Closed
//!
//! Cycle detection uses DFS coloring. Invalid edges or nodes produce errors.
//!
//! Patent Pending — Vanian Technologies Pvt Ltd.

pub mod node;
pub mod edge;
pub mod dag;
