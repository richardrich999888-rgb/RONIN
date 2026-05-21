// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Error types for AXIOM

use thiserror::Error;
use crate::hash::ContentHash;

/// Result type alias for AXIOM operations
pub type Result<T> = std::result::Result<T, AxiomError>;

/// Errors that can occur in AXIOM operations
#[derive(Error, Debug)]
pub enum AxiomError {
    /// Expression evaluation failed
    #[error("Evaluation error: {0}")]
    EvaluationError(String),

    /// Referenced hash not found in cache
    #[error("Cache miss for hash: {0}")]
    CacheMiss(ContentHash),

    /// Unknown function referenced
    #[error("Unknown function: {0}")]
    UnknownFunction(String),

    /// Type mismatch in operation
    #[error("Type error: expected {expected}, got {actual}")]
    TypeError {
        expected: &'static str,
        actual: &'static str,
    },

    /// Invalid expression structure
    #[error("Invalid expression: {0}")]
    InvalidExpression(String),

    /// Serialization error
    #[error("Serialization error: {0}")]
    SerializationError(#[from] serde_json::Error),

    /// Cyclic dependency detected
    #[error("Cyclic dependency detected involving: {0}")]
    CyclicDependency(ContentHash),

    /// Operation timed out
    #[error("Operation timed out after {0:?}")]
    Timeout(std::time::Duration),

    /// Generic internal error
    #[error("Internal error: {0}")]
    Internal(String),
}
