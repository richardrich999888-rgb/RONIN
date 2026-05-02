// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// AXIOM - Algebraic eXecution with Identity-Ordered Materialization
// A deterministic dataflow runtime that eliminates redundant computation.

//! # AXIOM
//!
//! AXIOM is a deterministic dataflow runtime that eliminates redundant computation
//! across distributed systems by treating data transformations as algebraic expressions
//! with identity-tagged memoization.
//!
//! ## Core Concepts
//!
//! - **Expression Algebra**: All computations represented as algebraic expressions
//! - **Normalization**: Algebraic rewrite rules for semantic equivalence
//! - **Content Addressing**: BLAKE3 hashing of normalized expressions
//! - **Precise Invalidation**: Dependency-aware cache invalidation
//!
//! ## Example
//!
//! ```rust
//! use axiom::{Expr, Value, Runtime};
//!
//! let runtime = Runtime::new();
//!
//! // Create an expression
//! let expr = Expr::apply_named("add", vec![
//!     Expr::constant(Value::int(1)),
//!     Expr::constant(Value::int(2)),
//! ]);
//!
//! // Execute with automatic caching
//! let result = runtime.execute(expr).unwrap();
//! assert_eq!(result, Value::int(3));
//! ```

pub mod expr;
pub mod hash;
pub mod normalize;
pub mod value;
pub mod cache;
pub mod executor;
pub mod depend;
pub mod invalidate;
pub mod error;
pub mod runtime;

pub use expr::Expr;
pub use hash::ContentHash;
pub use value::Value;
pub use cache::Cache;
pub use executor::Executor;
pub use depend::DependencyGraph;
pub use invalidate::Invalidator;
pub use error::{AxiomError, Result};
pub use runtime::Runtime;

/// AXIOM version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
