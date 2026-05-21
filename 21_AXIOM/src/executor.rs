// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Expression Executor for AXIOM
//
// This module provides the parallel expression evaluator that:
// 1. Checks cache before computing
// 2. Evaluates expressions with DAG-based parallel execution
// 3. Stores results in cache for future reuse

use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

use crate::cache::Cache;
use crate::error::{AxiomError, Result};
use crate::expr::Expr;
use crate::hash::{hash_expr, ContentHash};
use crate::normalize::Normalizer;
use crate::value::Value;

/// Function registry for user-defined functions
pub type FunctionImpl = Arc<dyn Fn(&[Value]) -> Result<Value> + Send + Sync>;

/// Executor configuration
#[derive(Debug, Clone)]
pub struct ExecutorConfig {
    /// Maximum recursion depth
    pub max_depth: usize,
    /// Whether to normalize before evaluation
    pub normalize: bool,
    /// Whether to use cache
    pub use_cache: bool,
    /// Parallel threshold (min items for parallel execution)
    pub parallel_threshold: usize,
}

impl Default for ExecutorConfig {
    fn default() -> Self {
        ExecutorConfig {
            max_depth: 1000,
            normalize: true,
            use_cache: true,
            parallel_threshold: 4,
        }
    }
}

/// Execution context with variable bindings
#[derive(Clone)]
pub struct Context {
    bindings: HashMap<String, Value>,
}

impl Context {
    pub fn new() -> Self {
        Context {
            bindings: HashMap::new(),
        }
    }

    pub fn with_binding(mut self, name: String, value: Value) -> Self {
        self.bindings.insert(name, value);
        self
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.bindings.get(name)
    }

    pub fn extend(&self, name: String, value: Value) -> Self {
        let mut new_ctx = self.clone();
        new_ctx.bindings.insert(name, value);
        new_ctx
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

/// Expression executor with caching and parallel evaluation
pub struct Executor {
    /// Configuration
    config: ExecutorConfig,
    /// Cache for computed results
    cache: Arc<Cache>,
    /// Normalizer for expression optimization
    normalizer: Normalizer,
    /// User-defined functions
    functions: HashMap<ContentHash, FunctionImpl>,
}

impl Executor {
    /// Create a new executor with default configuration
    pub fn new(cache: Arc<Cache>) -> Self {
        Executor {
            config: ExecutorConfig::default(),
            cache,
            normalizer: Normalizer::new(),
            functions: HashMap::new(),
        }
    }

    /// Create an executor with custom configuration
    pub fn with_config(cache: Arc<Cache>, config: ExecutorConfig) -> Self {
        Executor {
            config,
            cache,
            normalizer: Normalizer::new(),
            functions: HashMap::new(),
        }
    }

    /// Register a user-defined function
    pub fn register_function<F>(&mut self, name: &str, f: F)
    where
        F: Fn(&[Value]) -> Result<Value> + Send + Sync + 'static,
    {
        let hash = ContentHash::from_bytes(name.as_bytes());
        self.functions.insert(hash, Arc::new(f));
    }

    /// Execute an expression
    pub fn execute(&self, expr: Expr) -> Result<Value> {
        self.execute_with_context(expr, &Context::new())
    }

    /// Execute an expression with context
    pub fn execute_with_context(&self, expr: Expr, ctx: &Context) -> Result<Value> {
        // Normalize if configured
        let expr = if self.config.normalize {
            self.normalizer.normalize(expr)
        } else {
            expr
        };

        self.eval(&expr, ctx, 0)
    }

    fn eval(&self, expr: &Expr, ctx: &Context, depth: usize) -> Result<Value> {
        if depth > self.config.max_depth {
            return Err(AxiomError::EvaluationError(
                "Maximum recursion depth exceeded".to_string(),
            ));
        }

        // Check cache first (if enabled)
        if self.config.use_cache {
            let hash = hash_expr(expr);
            if let Some(value) = self.cache.get(&hash) {
                return Ok(value);
            }
        }

        let result = self.eval_uncached(expr, ctx, depth)?;

        // Store in cache
        if self.config.use_cache {
            let hash = hash_expr(expr);
            self.cache.insert(hash, result.clone());
        }

        Ok(result)
    }

    fn eval_uncached(&self, expr: &Expr, ctx: &Context, depth: usize) -> Result<Value> {
        match expr {
            Expr::Const(value) => Ok(value.clone()),

            Expr::Ref(hash) => {
                self.cache.get(hash).ok_or_else(|| AxiomError::CacheMiss(hash.clone()))
            }

            Expr::Var(name) => {
                ctx.get(name)
                    .cloned()
                    .ok_or_else(|| AxiomError::EvaluationError(format!("Unbound variable: {}", name)))
            }

            Expr::Identity => Err(AxiomError::EvaluationError(
                "Cannot evaluate identity without argument".to_string(),
            )),

            Expr::Apply { function, args } => {
                // Evaluate arguments (potentially in parallel)
                let arg_values = self.eval_args(args, ctx, depth)?;

                // Look up function
                self.call_function(function, &arg_values)
            }

            Expr::Compose { outer, inner } => {
                // Evaluate inner first
                let inner_val = self.eval(inner, ctx, depth + 1)?;
                
                // Then evaluate outer with inner result
                // For composed functions, we need to apply outer to inner result
                match outer.as_ref() {
                    Expr::Apply { function, args } => {
                        let mut arg_values: Vec<Value> = args
                            .iter()
                            .map(|a| self.eval(a, ctx, depth + 1))
                            .collect::<Result<Vec<_>>>()?;
                        arg_values.insert(0, inner_val);
                        self.call_function(function, &arg_values)
                    }
                    _ => {
                        // Evaluate outer with inner as implicit argument
                        // This is a simplified handling
                        self.eval(outer, ctx, depth + 1)
                    }
                }
            }

            Expr::Par(exprs) => {
                // Parallel evaluation
                let values = self.eval_parallel(exprs, ctx, depth)?;
                Ok(Value::Array(values))
            }

            Expr::Cond { condition, consequent, alternative } => {
                let cond_val = self.eval(condition, ctx, depth + 1)?;
                
                match cond_val {
                    Value::Bool(true) => self.eval(consequent, ctx, depth + 1),
                    Value::Bool(false) => self.eval(alternative, ctx, depth + 1),
                    _ => Err(AxiomError::TypeError {
                        expected: "bool",
                        actual: cond_val.type_name(),
                    }),
                }
            }

            Expr::Fold { function, init, collection } => {
                let init_val = self.eval(init, ctx, depth + 1)?;
                let coll_val = self.eval(collection, ctx, depth + 1)?;

                match coll_val {
                    Value::Array(items) => {
                        let mut acc = init_val;
                        for item in items {
                            acc = self.call_function(function, &[acc, item])?;
                        }
                        Ok(acc)
                    }
                    _ => Err(AxiomError::TypeError {
                        expected: "array",
                        actual: coll_val.type_name(),
                    }),
                }
            }

            Expr::Let { name, value, body } => {
                let val = self.eval(value, ctx, depth + 1)?;
                let new_ctx = ctx.extend(name.clone(), val);
                self.eval(body, &new_ctx, depth + 1)
            }
        }
    }

    fn eval_args(&self, args: &[Expr], ctx: &Context, depth: usize) -> Result<Vec<Value>> {
        if args.len() >= self.config.parallel_threshold {
            self.eval_parallel(args, ctx, depth)
        } else {
            args.iter()
                .map(|a| self.eval(a, ctx, depth + 1))
                .collect()
        }
    }

    fn eval_parallel(&self, exprs: &[Expr], ctx: &Context, depth: usize) -> Result<Vec<Value>> {
        if exprs.len() < self.config.parallel_threshold {
            return exprs.iter()
                .map(|e| self.eval(e, ctx, depth + 1))
                .collect();
        }

        // Use rayon for parallel evaluation
        exprs
            .par_iter()
            .map(|e| self.eval(e, ctx, depth + 1))
            .collect()
    }

    fn call_function(&self, function: &ContentHash, args: &[Value]) -> Result<Value> {
        // Check user-defined functions first
        if let Some(f) = self.functions.get(function) {
            return f(args);
        }

        // Built-in functions
        self.call_builtin(function, args)
    }

    fn call_builtin(&self, function: &ContentHash, args: &[Value]) -> Result<Value> {
        // Match against known built-in function hashes
        let add_hash = ContentHash::from_bytes(b"add");
        let sub_hash = ContentHash::from_bytes(b"sub");
        let mul_hash = ContentHash::from_bytes(b"mul");
        let div_hash = ContentHash::from_bytes(b"div");
        let eq_hash = ContentHash::from_bytes(b"eq");
        let lt_hash = ContentHash::from_bytes(b"lt");
        let gt_hash = ContentHash::from_bytes(b"gt");
        let not_hash = ContentHash::from_bytes(b"not");
        let and_hash = ContentHash::from_bytes(b"and");
        let or_hash = ContentHash::from_bytes(b"or");
        let len_hash = ContentHash::from_bytes(b"len");
        let concat_hash = ContentHash::from_bytes(b"concat");
        let head_hash = ContentHash::from_bytes(b"head");
        let tail_hash = ContentHash::from_bytes(b"tail");
        let cons_hash = ContentHash::from_bytes(b"cons");

        if function == &add_hash {
            self.builtin_add(args)
        } else if function == &sub_hash {
            self.builtin_sub(args)
        } else if function == &mul_hash {
            self.builtin_mul(args)
        } else if function == &div_hash {
            self.builtin_div(args)
        } else if function == &eq_hash {
            Ok(Value::Bool(args.get(0) == args.get(1)))
        } else if function == &lt_hash {
            self.builtin_lt(args)
        } else if function == &gt_hash {
            self.builtin_gt(args)
        } else if function == &not_hash {
            self.builtin_not(args)
        } else if function == &and_hash {
            self.builtin_and(args)
        } else if function == &or_hash {
            self.builtin_or(args)
        } else if function == &len_hash {
            self.builtin_len(args)
        } else if function == &concat_hash {
            self.builtin_concat(args)
        } else if function == &head_hash {
            self.builtin_head(args)
        } else if function == &tail_hash {
            self.builtin_tail(args)
        } else if function == &cons_hash {
            self.builtin_cons(args)
        } else {
            Err(AxiomError::UnknownFunction(function.to_hex_short()))
        }
    }

    fn builtin_add(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("add requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::float(a.0 + b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_sub(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("sub requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a - b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::float(a.0 - b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_mul(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("mul requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a * b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::float(a.0 * b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_div(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("div requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) if *b != 0 => Ok(Value::Int(a / b)),
            (Value::Int(_), Value::Int(_)) => Err(AxiomError::EvaluationError("division by zero".to_string())),
            (Value::Float(a), Value::Float(b)) => Ok(Value::float(a.0 / b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_lt(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("lt requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a < b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Bool(a.0 < b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_gt(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("gt requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Bool(a > b)),
            (Value::Float(a), Value::Float(b)) => Ok(Value::Bool(a.0 > b.0)),
            _ => Err(AxiomError::TypeError { expected: "int or float", actual: args[0].type_name() }),
        }
    }

    fn builtin_not(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 1 {
            return Err(AxiomError::EvaluationError("not requires 1 argument".to_string()));
        }
        match &args[0] {
            Value::Bool(b) => Ok(Value::Bool(!b)),
            _ => Err(AxiomError::TypeError { expected: "bool", actual: args[0].type_name() }),
        }
    }

    fn builtin_and(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("and requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Bool(a), Value::Bool(b)) => Ok(Value::Bool(*a && *b)),
            _ => Err(AxiomError::TypeError { expected: "bool", actual: args[0].type_name() }),
        }
    }

    fn builtin_or(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("or requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::Bool(a), Value::Bool(b)) => Ok(Value::Bool(*a || *b)),
            _ => Err(AxiomError::TypeError { expected: "bool", actual: args[0].type_name() }),
        }
    }

    fn builtin_len(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 1 {
            return Err(AxiomError::EvaluationError("len requires 1 argument".to_string()));
        }
        match &args[0] {
            Value::String(s) => Ok(Value::Int(s.len() as i64)),
            Value::Array(a) => Ok(Value::Int(a.len() as i64)),
            Value::Bytes(b) => Ok(Value::Int(b.len() as i64)),
            _ => Err(AxiomError::TypeError { expected: "string, array, or bytes", actual: args[0].type_name() }),
        }
    }

    fn builtin_concat(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("concat requires 2 arguments".to_string()));
        }
        match (&args[0], &args[1]) {
            (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{}{}", a, b))),
            (Value::Array(a), Value::Array(b)) => {
                let mut result = a.clone();
                result.extend(b.clone());
                Ok(Value::Array(result))
            }
            _ => Err(AxiomError::TypeError { expected: "string or array", actual: args[0].type_name() }),
        }
    }

    fn builtin_head(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 1 {
            return Err(AxiomError::EvaluationError("head requires 1 argument".to_string()));
        }
        match &args[0] {
            Value::Array(a) if !a.is_empty() => Ok(a[0].clone()),
            Value::Array(_) => Err(AxiomError::EvaluationError("head of empty array".to_string())),
            _ => Err(AxiomError::TypeError { expected: "array", actual: args[0].type_name() }),
        }
    }

    fn builtin_tail(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 1 {
            return Err(AxiomError::EvaluationError("tail requires 1 argument".to_string()));
        }
        match &args[0] {
            Value::Array(a) if !a.is_empty() => Ok(Value::Array(a[1..].to_vec())),
            Value::Array(_) => Err(AxiomError::EvaluationError("tail of empty array".to_string())),
            _ => Err(AxiomError::TypeError { expected: "array", actual: args[0].type_name() }),
        }
    }

    fn builtin_cons(&self, args: &[Value]) -> Result<Value> {
        if args.len() != 2 {
            return Err(AxiomError::EvaluationError("cons requires 2 arguments".to_string()));
        }
        match &args[1] {
            Value::Array(a) => {
                let mut result = vec![args[0].clone()];
                result.extend(a.clone());
                Ok(Value::Array(result))
            }
            _ => Err(AxiomError::TypeError { expected: "array as second argument", actual: args[1].type_name() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn make_executor() -> Executor {
        Executor::new(Arc::new(Cache::new()))
    }

    #[test]
    fn test_eval_const() {
        let executor = make_executor();
        let expr = Expr::constant(Value::int(42));
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(42));
    }

    #[test]
    fn test_eval_add() {
        let executor = make_executor();
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(3));
    }

    #[test]
    fn test_eval_cond() {
        let executor = make_executor();
        
        let expr = Expr::cond(
            Expr::constant(Value::bool(true)),
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        );
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(1));
    }

    #[test]
    fn test_eval_par() {
        let executor = make_executor();
        
        let expr = Expr::par(vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
            Expr::constant(Value::int(3)),
        ]);
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::Array(vec![
            Value::int(1),
            Value::int(2),
            Value::int(3),
        ]));
    }

    #[test]
    fn test_eval_let() {
        let executor = make_executor();
        
        // let x = 10 in add(x, 5)
        let expr = Expr::let_binding(
            "x",
            Expr::constant(Value::int(10)),
            Expr::apply_named("add", vec![
                Expr::var("x"),
                Expr::constant(Value::int(5)),
            ]),
        );
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(15));
    }

    #[test]
    fn test_eval_fold() {
        let executor = make_executor();
        
        // fold(add, 0, [1, 2, 3]) = 6
        let expr = Expr::fold(
            ContentHash::from_bytes(b"add"),
            Expr::constant(Value::int(0)),
            Expr::constant(Value::Array(vec![
                Value::int(1),
                Value::int(2),
                Value::int(3),
            ])),
        );
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(6));
    }

    #[test]
    fn test_caching() {
        let cache = Arc::new(Cache::new());
        let executor = Executor::new(Arc::clone(&cache));
        
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        
        // First execution
        executor.execute(expr.clone()).unwrap();
        
        // Check cache hit
        let hits_before = cache.stats().hits.load(std::sync::atomic::Ordering::Relaxed);
        executor.execute(expr).unwrap();
        let hits_after = cache.stats().hits.load(std::sync::atomic::Ordering::Relaxed);
        
        assert!(hits_after > hits_before);
    }

    #[test]
    fn test_custom_function() {
        let cache = Arc::new(Cache::new());
        let mut executor = Executor::new(cache);
        
        // Register custom function
        executor.register_function("double", |args| {
            if args.len() != 1 {
                return Err(AxiomError::EvaluationError("double requires 1 argument".to_string()));
            }
            match &args[0] {
                Value::Int(n) => Ok(Value::Int(n * 2)),
                _ => Err(AxiomError::TypeError { expected: "int", actual: args[0].type_name() }),
            }
        });
        
        let expr = Expr::apply_named("double", vec![
            Expr::constant(Value::int(21)),
        ]);
        
        let result = executor.execute(expr).unwrap();
        assert_eq!(result, Value::int(42));
    }
}
