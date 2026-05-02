// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// AXIOM Runtime
//
// The Runtime is the main entry point for using AXIOM. It combines:
// - Expression normalization
// - Content-addressed caching
// - Parallel execution
// - Dependency tracking
// - Precise invalidation

use std::sync::Arc;

use crate::cache::{Cache, CacheConfig};
use crate::depend::DependencyGraph;
use crate::error::Result;
use crate::executor::{Executor, ExecutorConfig, Context, FunctionImpl};
use crate::hash::{hash_expr, ContentHash};
use crate::invalidate::{Invalidator, InvalidatorConfig};
use crate::normalize::{Normalizer, NormalizerConfig};
use crate::expr::Expr;
use crate::value::Value;

/// Configuration for the AXIOM runtime
#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub cache: CacheConfig,
    pub executor: ExecutorConfig,
    pub normalizer: NormalizerConfig,
    pub invalidator: InvalidatorConfig,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        RuntimeConfig {
            cache: CacheConfig::default(),
            executor: ExecutorConfig::default(),
            normalizer: NormalizerConfig::default(),
            invalidator: InvalidatorConfig::default(),
        }
    }
}

/// The AXIOM Runtime
///
/// This is the main interface for using AXIOM. It provides:
/// - Expression execution with automatic caching
/// - Dependency tracking for precise invalidation
/// - Built-in and custom function support
///
/// # Example
///
/// ```rust
/// use axiom::{Runtime, Expr, Value};
///
/// let runtime = Runtime::new();
///
/// // Execute an expression
/// let expr = Expr::apply_named("add", vec![
///     Expr::constant(Value::int(1)),
///     Expr::constant(Value::int(2)),
/// ]);
///
/// let result = runtime.execute(expr).unwrap();
/// assert_eq!(result, Value::int(3));
/// ```
pub struct Runtime {
    /// The expression cache
    cache: Arc<Cache>,
    /// The dependency graph
    graph: Arc<DependencyGraph>,
    /// The normalizer
    normalizer: Normalizer,
    /// The executor
    executor: Executor,
    /// The invalidator
    invalidator: Invalidator,
}

impl Runtime {
    /// Create a new runtime with default configuration
    pub fn new() -> Self {
        Runtime::with_config(RuntimeConfig::default())
    }

    /// Create a runtime with custom configuration
    pub fn with_config(config: RuntimeConfig) -> Self {
        let cache = Arc::new(Cache::with_config(config.cache));
        let executor = Executor::with_config(Arc::clone(&cache), config.executor);
        
        Runtime {
            cache,
            graph: Arc::new(DependencyGraph::new()),
            normalizer: Normalizer::with_config(config.normalizer),
            executor,
            invalidator: Invalidator::with_config(config.invalidator),
        }
    }

    /// Execute an expression
    ///
    /// The expression is:
    /// 1. Normalized to canonical form
    /// 2. Checked against cache
    /// 3. Executed if not cached
    /// 4. Stored in cache with dependency tracking
    pub fn execute(&self, expr: Expr) -> Result<Value> {
        // Normalize
        let normalized = self.normalizer.normalize(expr);
        
        // Register dependencies
        let hash = self.graph.register(&normalized);
        
        // Check cache
        if let Some(value) = self.cache.get(&hash) {
            return Ok(value);
        }
        
        // Execute
        let result = self.executor.execute(normalized)?;
        
        // Store result
        self.cache.insert(hash, result.clone());
        
        Ok(result)
    }

    /// Execute with variable context
    pub fn execute_with_context(&self, expr: Expr, ctx: &Context) -> Result<Value> {
        let normalized = self.normalizer.normalize(expr);
        self.executor.execute_with_context(normalized, ctx)
    }

    /// Register a custom function
    pub fn register_function<F>(&mut self, name: &str, f: F)
    where
        F: Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
    {
        self.executor.register_function(name, f);
    }

    /// Invalidate a cached result and all its dependents
    pub fn invalidate(&self, hash: &ContentHash) {
        self.invalidator.invalidate(hash, &self.cache, &self.graph);
    }

    /// Invalidate by expression
    pub fn invalidate_expr(&self, expr: &Expr) {
        let normalized = self.normalizer.normalize(expr.clone());
        let hash = hash_expr(&normalized);
        self.invalidate(&hash);
    }

    /// Clear all cached data
    pub fn clear(&self) {
        self.invalidator.invalidate_all(&self.cache, &self.graph);
    }

    /// Get cache statistics
    pub fn cache_stats(&self) -> Arc<crate::cache::CacheStats> {
        self.cache.stats()
    }

    /// Get invalidation statistics
    pub fn invalidation_stats(&self) -> Arc<crate::invalidate::InvalidationStats> {
        self.invalidator.stats()
    }

    /// Get the number of cached entries
    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }

    /// Get the number of tracked dependencies
    pub fn dependency_count(&self) -> usize {
        self.graph.len()
    }

    /// Access the underlying cache
    pub fn cache(&self) -> &Arc<Cache> {
        &self.cache
    }

    /// Access the underlying dependency graph
    pub fn graph(&self) -> &Arc<DependencyGraph> {
        &self.graph
    }

    /// Compute the hash of an expression (after normalization)
    pub fn hash_expr(&self, expr: &Expr) -> ContentHash {
        let normalized = self.normalizer.normalize(expr.clone());
        hash_expr(&normalized)
    }

    /// Check if an expression result is cached
    pub fn is_cached(&self, expr: &Expr) -> bool {
        let hash = self.hash_expr(expr);
        self.cache.contains(&hash)
    }
}

impl Default for Runtime {
    fn default() -> Self {
        Self::new()
    }
}

/// Builder for Runtime with fluent API
pub struct RuntimeBuilder {
    config: RuntimeConfig,
}

impl RuntimeBuilder {
    pub fn new() -> Self {
        RuntimeBuilder {
            config: RuntimeConfig::default(),
        }
    }

    pub fn cache_max_entries(mut self, max: usize) -> Self {
        self.config.cache.max_entries = max;
        self
    }

    pub fn max_recursion_depth(mut self, depth: usize) -> Self {
        self.config.executor.max_depth = depth;
        self.config.normalizer.max_depth = depth;
        self
    }

    pub fn parallel_threshold(mut self, threshold: usize) -> Self {
        self.config.executor.parallel_threshold = threshold;
        self
    }

    pub fn disable_normalization(mut self) -> Self {
        self.config.executor.normalize = false;
        self
    }

    pub fn disable_cache(mut self) -> Self {
        self.config.executor.use_cache = false;
        self
    }

    pub fn disable_constant_folding(mut self) -> Self {
        self.config.normalizer.constant_folding = false;
        self
    }

    pub fn build(self) -> Runtime {
        Runtime::with_config(self.config)
    }
}

impl Default for RuntimeBuilder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AxiomError;

    #[test]
    fn test_runtime_execute_const() {
        let runtime = Runtime::new();
        let expr = Expr::constant(Value::int(42));
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(42));
    }

    #[test]
    fn test_runtime_execute_add() {
        let runtime = Runtime::new();
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(3));
    }

    #[test]
    fn test_runtime_caching() {
        let runtime = Runtime::new();
        
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(10)),
            Expr::constant(Value::int(20)),
        ]);
        
        // First execution
        let result1 = runtime.execute(expr.clone()).unwrap();
        assert_eq!(result1, Value::int(30));
        
        // Check it's cached
        assert!(runtime.is_cached(&expr));
        
        // Second execution should hit cache
        let hits_before = runtime.cache_stats().hits.load(std::sync::atomic::Ordering::Relaxed);
        let result2 = runtime.execute(expr).unwrap();
        let hits_after = runtime.cache_stats().hits.load(std::sync::atomic::Ordering::Relaxed);
        
        assert_eq!(result2, Value::int(30));
        assert!(hits_after > hits_before);
    }

    #[test]
    fn test_runtime_invalidation() {
        let runtime = Runtime::new();
        
        let expr = Expr::constant(Value::int(42));
        runtime.execute(expr.clone()).unwrap();
        
        assert!(runtime.is_cached(&expr));
        
        runtime.invalidate_expr(&expr);
        
        assert!(!runtime.is_cached(&expr));
    }

    #[test]
    fn test_runtime_custom_function() {
        let mut runtime = Runtime::new();
        
        runtime.register_function("square", |args| {
            if args.len() != 1 {
                return Err(AxiomError::EvaluationError("square requires 1 arg".to_string()));
            }
            match &args[0] {
                Value::Int(n) => Ok(Value::Int(n * n)),
                _ => Err(AxiomError::TypeError { expected: "int", actual: args[0].type_name() }),
            }
        });
        
        let expr = Expr::apply_named("square", vec![
            Expr::constant(Value::int(7)),
        ]);
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(49));
    }

    #[test]
    fn test_runtime_builder() {
        let runtime = RuntimeBuilder::new()
            .cache_max_entries(1000)
            .max_recursion_depth(500)
            .parallel_threshold(8)
            .build();
        
        let expr = Expr::constant(Value::int(42));
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(42));
    }

    #[test]
    fn test_complex_expression() {
        let runtime = Runtime::new();
        
        // (1 + 2) * (3 + 4) = 3 * 7 = 21
        let expr = Expr::apply_named("mul", vec![
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(3)),
                Expr::constant(Value::int(4)),
            ]),
        ]);
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(21));
    }

    #[test]
    fn test_let_expression() {
        let runtime = Runtime::new();
        
        // let x = 10 in let y = 20 in add(x, y)
        let expr = Expr::let_binding(
            "x",
            Expr::constant(Value::int(10)),
            Expr::let_binding(
                "y",
                Expr::constant(Value::int(20)),
                Expr::apply_named("add", vec![
                    Expr::var("x"),
                    Expr::var("y"),
                ]),
            ),
        );
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(30));
    }

    #[test]
    fn test_conditional() {
        let runtime = Runtime::new();
        
        // if 1 < 2 then 100 else 200
        let expr = Expr::cond(
            Expr::apply_named("lt", vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
            Expr::constant(Value::int(100)),
            Expr::constant(Value::int(200)),
        );
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(100));
    }

    #[test]
    fn test_fold_sum() {
        let runtime = Runtime::new();
        
        // fold(add, 0, [1, 2, 3, 4, 5]) = 15
        let expr = Expr::fold(
            ContentHash::from_bytes(b"add"),
            Expr::constant(Value::int(0)),
            Expr::constant(Value::Array(vec![
                Value::int(1),
                Value::int(2),
                Value::int(3),
                Value::int(4),
                Value::int(5),
            ])),
        );
        
        let result = runtime.execute(expr).unwrap();
        assert_eq!(result, Value::int(15));
    }
}
