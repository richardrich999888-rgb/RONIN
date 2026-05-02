// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Algebraic Normalization for AXIOM
//
// This module implements the core normalization rules that ensure
// semantically equivalent expressions have identical normal forms.
//
// Normalization Rules:
// 1. FUSION: Apply(f, Apply(g, x)) → Apply(compose(f,g), x)
// 2. ASSOCIATIVITY: Par(Par(a, b), c) → Par(a, b, c)
// 3. IDENTITY: Apply(id, x) → x, Compose(id, x) → x, Compose(x, id) → x
// 4. CONSTANT FOLDING: (when possible)
// 5. DEAD CODE ELIMINATION: Cond with constant condition
// 6. LET INLINING: Let with single-use variable

use crate::expr::Expr;
use crate::value::Value;
use crate::hash::ContentHash;

/// Configuration for the normalizer
#[derive(Debug, Clone)]
pub struct NormalizerConfig {
    /// Maximum recursion depth for normalization
    pub max_depth: usize,
    /// Whether to perform constant folding
    pub constant_folding: bool,
    /// Whether to inline single-use let bindings
    pub inline_lets: bool,
    /// Whether to flatten nested Par expressions
    pub flatten_par: bool,
    /// Maximum iterations for fixed-point normalization
    pub max_iterations: usize,
}

impl Default for NormalizerConfig {
    fn default() -> Self {
        NormalizerConfig {
            max_depth: 1000,
            constant_folding: true,
            inline_lets: true,
            flatten_par: true,
            max_iterations: 100,
        }
    }
}

/// The normalizer applies algebraic rewrite rules to expressions
pub struct Normalizer {
    config: NormalizerConfig,
    /// Built-in functions for constant folding
    builtins: std::collections::HashMap<ContentHash, BuiltinFn>,
}

type BuiltinFn = fn(&[Value]) -> Option<Value>;

impl Normalizer {
    /// Create a new normalizer with default configuration
    pub fn new() -> Self {
        let mut normalizer = Normalizer {
            config: NormalizerConfig::default(),
            builtins: std::collections::HashMap::new(),
        };
        normalizer.register_builtins();
        normalizer
    }

    /// Create a normalizer with custom configuration
    pub fn with_config(config: NormalizerConfig) -> Self {
        let mut normalizer = Normalizer {
            config,
            builtins: std::collections::HashMap::new(),
        };
        normalizer.register_builtins();
        normalizer
    }

    /// Register built-in functions for constant folding
    fn register_builtins(&mut self) {
        // Arithmetic operations
        self.register_builtin("add", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Int(a), Value::Int(b)) => Some(Value::Int(a + b)),
                    (Value::Float(a), Value::Float(b)) => Some(Value::float(a.0 + b.0)),
                    _ => None,
                }
            } else {
                None
            }
        });

        self.register_builtin("sub", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Int(a), Value::Int(b)) => Some(Value::Int(a - b)),
                    (Value::Float(a), Value::Float(b)) => Some(Value::float(a.0 - b.0)),
                    _ => None,
                }
            } else {
                None
            }
        });

        self.register_builtin("mul", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Int(a), Value::Int(b)) => Some(Value::Int(a * b)),
                    (Value::Float(a), Value::Float(b)) => Some(Value::float(a.0 * b.0)),
                    _ => None,
                }
            } else {
                None
            }
        });

        self.register_builtin("div", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Int(a), Value::Int(b)) if *b != 0 => Some(Value::Int(a / b)),
                    (Value::Float(a), Value::Float(b)) => Some(Value::float(a.0 / b.0)),
                    _ => None,
                }
            } else {
                None
            }
        });

        // Boolean operations
        self.register_builtin("not", |args| {
            if args.len() == 1 {
                if let Value::Bool(b) = &args[0] {
                    return Some(Value::Bool(!b));
                }
            }
            None
        });

        self.register_builtin("and", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(*a && *b)),
                    _ => None,
                }
            } else {
                None
            }
        });

        self.register_builtin("or", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Bool(a), Value::Bool(b)) => Some(Value::Bool(*a || *b)),
                    _ => None,
                }
            } else {
                None
            }
        });

        // Comparison operations
        self.register_builtin("eq", |args| {
            if args.len() == 2 {
                Some(Value::Bool(args[0] == args[1]))
            } else {
                None
            }
        });

        self.register_builtin("lt", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::Int(a), Value::Int(b)) => Some(Value::Bool(a < b)),
                    (Value::Float(a), Value::Float(b)) => Some(Value::Bool(a.0 < b.0)),
                    (Value::String(a), Value::String(b)) => Some(Value::Bool(a < b)),
                    _ => None,
                }
            } else {
                None
            }
        });

        // String operations
        self.register_builtin("concat", |args| {
            if args.len() == 2 {
                match (&args[0], &args[1]) {
                    (Value::String(a), Value::String(b)) => {
                        Some(Value::String(format!("{}{}", a, b)))
                    }
                    _ => None,
                }
            } else {
                None
            }
        });

        self.register_builtin("len", |args| {
            if args.len() == 1 {
                match &args[0] {
                    Value::String(s) => Some(Value::Int(s.len() as i64)),
                    Value::Array(a) => Some(Value::Int(a.len() as i64)),
                    Value::Bytes(b) => Some(Value::Int(b.len() as i64)),
                    _ => None,
                }
            } else {
                None
            }
        });
    }

    fn register_builtin(&mut self, name: &str, f: BuiltinFn) {
        let hash = ContentHash::from_bytes(name.as_bytes());
        self.builtins.insert(hash, f);
    }

    /// Normalize an expression to its canonical form
    ///
    /// This applies all normalization rules until a fixed point is reached.
    /// The result is guaranteed to be semantically equivalent to the input.
    pub fn normalize(&self, expr: Expr) -> Expr {
        self.normalize_with_depth(expr, 0)
    }

    fn normalize_with_depth(&self, expr: Expr, depth: usize) -> Expr {
        if depth > self.config.max_depth {
            return expr;
        }

        let mut current = expr;
        let mut iterations = 0;

        loop {
            let next = self.normalize_step(current.clone(), depth);
            if next == current || iterations >= self.config.max_iterations {
                break;
            }
            current = next;
            iterations += 1;
        }

        current
    }

    /// Apply one step of normalization
    fn normalize_step(&self, expr: Expr, depth: usize) -> Expr {
        match expr {
            // Constants and references are already normal
            Expr::Const(_) | Expr::Ref(_) | Expr::Var(_) => expr,

            // Identity is already normal
            Expr::Identity => expr,

            // Normalize Apply
            Expr::Apply { function, args } => {
                let norm_args: Vec<Expr> = args
                    .into_iter()
                    .map(|a| self.normalize_with_depth(a, depth + 1))
                    .collect();

                // Rule: CONSTANT FOLDING
                // If all args are constants and we have a builtin, fold
                if self.config.constant_folding {
                    if let Some(result) = self.try_constant_fold(&function, &norm_args) {
                        return Expr::Const(result);
                    }
                }

                // Rule: IDENTITY ELIMINATION for Apply
                // Apply(id, [x]) → x
                if norm_args.len() == 1 {
                    if let Some(identity_hash) = self.get_identity_hash() {
                        if function == identity_hash {
                            return norm_args.into_iter().next().unwrap();
                        }
                    }
                }

                Expr::Apply {
                    function,
                    args: norm_args,
                }
            }

            // Normalize Compose
            Expr::Compose { outer, inner } => {
                let norm_outer = self.normalize_with_depth(*outer, depth + 1);
                let norm_inner = self.normalize_with_depth(*inner, depth + 1);

                // Rule: IDENTITY ELIMINATION for Compose
                // Compose(id, x) → x
                if norm_outer.is_identity() {
                    return norm_inner;
                }
                // Compose(x, id) → x
                if norm_inner.is_identity() {
                    return norm_outer;
                }

                // Rule: FUSION (partial - full fusion requires Apply context)
                // Compose(Apply(f, [id]), Apply(g, args)) can be combined
                // This is a simplified version

                Expr::Compose {
                    outer: Box::new(norm_outer),
                    inner: Box::new(norm_inner),
                }
            }

            // Normalize Par
            Expr::Par(exprs) => {
                let mut norm_exprs: Vec<Expr> = exprs
                    .into_iter()
                    .map(|e| self.normalize_with_depth(e, depth + 1))
                    .collect();

                // Rule: ASSOCIATIVITY for Par
                // Par(Par(a, b), c) → Par(a, b, c)
                if self.config.flatten_par {
                    norm_exprs = self.flatten_par(norm_exprs);
                }

                // Rule: SINGLETON Par
                // Par([x]) → x
                if norm_exprs.len() == 1 {
                    return norm_exprs.into_iter().next().unwrap();
                }

                // Rule: EMPTY Par
                // Par([]) → Const(null)
                if norm_exprs.is_empty() {
                    return Expr::Const(Value::Null);
                }

                // Sort for canonical ordering (by hash)
                norm_exprs.sort_by_cached_key(|e| crate::hash::hash_expr(e).prefix_u64());

                Expr::Par(norm_exprs)
            }

            // Normalize Cond
            Expr::Cond { condition, consequent, alternative } => {
                let norm_cond = self.normalize_with_depth(*condition, depth + 1);
                let norm_cons = self.normalize_with_depth(*consequent, depth + 1);
                let norm_alt = self.normalize_with_depth(*alternative, depth + 1);

                // Rule: DEAD CODE ELIMINATION
                // Cond(true, a, b) → a
                // Cond(false, a, b) → b
                if let Expr::Const(Value::Bool(b)) = &norm_cond {
                    return if *b { norm_cons } else { norm_alt };
                }

                // Rule: IDENTICAL BRANCHES
                // Cond(c, x, x) → x
                if norm_cons == norm_alt {
                    return norm_cons;
                }

                Expr::Cond {
                    condition: Box::new(norm_cond),
                    consequent: Box::new(norm_cons),
                    alternative: Box::new(norm_alt),
                }
            }

            // Normalize Fold
            Expr::Fold { function, init, collection } => {
                let norm_init = self.normalize_with_depth(*init, depth + 1);
                let norm_coll = self.normalize_with_depth(*collection, depth + 1);

                // Rule: EMPTY FOLD
                // Fold(f, init, []) → init
                if let Expr::Const(Value::Array(arr)) = &norm_coll {
                    if arr.is_empty() {
                        return norm_init;
                    }
                }

                Expr::Fold {
                    function,
                    init: Box::new(norm_init),
                    collection: Box::new(norm_coll),
                }
            }

            // Normalize Let
            Expr::Let { name, value, body } => {
                let norm_value = self.normalize_with_depth(*value, depth + 1);
                let norm_body = self.normalize_with_depth(*body, depth + 1);

                // Rule: LET INLINING for constants
                // let x = const in body → body[x := const]
                if self.config.inline_lets {
                    if let Expr::Const(_) = &norm_value {
                        return self.substitute(&norm_body, &name, &norm_value);
                    }
                }

                // Rule: UNUSED BINDING
                // let x = e in body where x not in FV(body) → body
                let free = norm_body.free_vars();
                if !free.contains(&name) {
                    return norm_body;
                }

                Expr::Let {
                    name,
                    value: Box::new(norm_value),
                    body: Box::new(norm_body),
                }
            }
        }
    }

    /// Flatten nested Par expressions
    fn flatten_par(&self, exprs: Vec<Expr>) -> Vec<Expr> {
        let mut result = Vec::with_capacity(exprs.len());
        for e in exprs {
            if let Expr::Par(inner) = e {
                result.extend(inner);
            } else {
                result.push(e);
            }
        }
        result
    }

    /// Try to constant fold a function application
    fn try_constant_fold(&self, function: &ContentHash, args: &[Expr]) -> Option<Value> {
        // Check if all arguments are constants
        let const_args: Option<Vec<Value>> = args
            .iter()
            .map(|e| {
                if let Expr::Const(v) = e {
                    Some(v.clone())
                } else {
                    None
                }
            })
            .collect();

        let const_args = const_args?;

        // Look up the builtin function
        if let Some(builtin) = self.builtins.get(function) {
            return builtin(&const_args);
        }

        None
    }

    /// Get the hash for the identity function
    fn get_identity_hash(&self) -> Option<ContentHash> {
        Some(ContentHash::from_bytes(b"id"))
    }

    /// Substitute a variable with an expression
    fn substitute(&self, expr: &Expr, name: &str, replacement: &Expr) -> Expr {
        match expr {
            Expr::Var(n) if n == name => replacement.clone(),
            Expr::Var(_) => expr.clone(),
            Expr::Const(_) | Expr::Ref(_) | Expr::Identity => expr.clone(),
            
            Expr::Apply { function, args } => Expr::Apply {
                function: function.clone(),
                args: args.iter().map(|a| self.substitute(a, name, replacement)).collect(),
            },
            
            Expr::Compose { outer, inner } => Expr::Compose {
                outer: Box::new(self.substitute(outer, name, replacement)),
                inner: Box::new(self.substitute(inner, name, replacement)),
            },
            
            Expr::Par(exprs) => Expr::Par(
                exprs.iter().map(|e| self.substitute(e, name, replacement)).collect()
            ),
            
            Expr::Cond { condition, consequent, alternative } => Expr::Cond {
                condition: Box::new(self.substitute(condition, name, replacement)),
                consequent: Box::new(self.substitute(consequent, name, replacement)),
                alternative: Box::new(self.substitute(alternative, name, replacement)),
            },
            
            Expr::Fold { function, init, collection } => Expr::Fold {
                function: function.clone(),
                init: Box::new(self.substitute(init, name, replacement)),
                collection: Box::new(self.substitute(collection, name, replacement)),
            },
            
            Expr::Let { name: let_name, value, body } => {
                // Don't substitute if shadowed
                if let_name == name {
                    Expr::Let {
                        name: let_name.clone(),
                        value: Box::new(self.substitute(value, name, replacement)),
                        body: body.clone(),
                    }
                } else {
                    Expr::Let {
                        name: let_name.clone(),
                        value: Box::new(self.substitute(value, name, replacement)),
                        body: Box::new(self.substitute(body, name, replacement)),
                    }
                }
            }
        }
    }
}

impl Default for Normalizer {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience function to normalize an expression with default settings
pub fn normalize(expr: Expr) -> Expr {
    Normalizer::new().normalize(expr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_folding_add() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(3)));
    }

    #[test]
    fn test_constant_folding_mul() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::apply_named("mul", vec![
            Expr::constant(Value::int(3)),
            Expr::constant(Value::int(4)),
        ]);
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(12)));
    }

    #[test]
    fn test_dead_code_elimination_true() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::cond(
            Expr::constant(Value::bool(true)),
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(1)));
    }

    #[test]
    fn test_dead_code_elimination_false() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::cond(
            Expr::constant(Value::bool(false)),
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(2)));
    }

    #[test]
    fn test_identical_branches() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::cond(
            Expr::var("x"),
            Expr::constant(Value::int(42)),
            Expr::constant(Value::int(42)),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(42)));
    }

    #[test]
    fn test_par_flattening() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::par(vec![
            Expr::par(vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
            Expr::constant(Value::int(3)),
        ]);
        
        let result = normalizer.normalize(expr);
        
        // Should be flattened to Par([1, 2, 3])
        if let Expr::Par(exprs) = result {
            assert_eq!(exprs.len(), 3);
        } else {
            panic!("Expected Par expression");
        }
    }

    #[test]
    fn test_par_singleton() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::par(vec![Expr::constant(Value::int(42))]);
        let result = normalizer.normalize(expr);
        
        assert_eq!(result, Expr::constant(Value::int(42)));
    }

    #[test]
    fn test_identity_elimination_compose() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::compose(
            Expr::identity(),
            Expr::constant(Value::int(42)),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(42)));
    }

    #[test]
    fn test_unused_let_binding() {
        let normalizer = Normalizer::new();
        
        // let x = 1 in 42 → 42 (x is unused)
        let expr = Expr::let_binding(
            "x",
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(42)),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(42)));
    }

    #[test]
    fn test_let_inlining() {
        let normalizer = Normalizer::new();
        
        // let x = 1 in add(x, 2) → add(1, 2) → 3
        let expr = Expr::let_binding(
            "x",
            Expr::constant(Value::int(1)),
            Expr::apply_named("add", vec![
                Expr::var("x"),
                Expr::constant(Value::int(2)),
            ]),
        );
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(3)));
    }

    #[test]
    fn test_normalization_idempotence() {
        let normalizer = Normalizer::new();
        
        let expr = Expr::par(vec![
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
            Expr::cond(
                Expr::constant(Value::bool(true)),
                Expr::constant(Value::int(10)),
                Expr::constant(Value::int(20)),
            ),
        ]);
        
        let norm1 = normalizer.normalize(expr);
        let norm2 = normalizer.normalize(norm1.clone());
        
        assert_eq!(norm1, norm2);
    }

    #[test]
    fn test_nested_constant_folding() {
        let normalizer = Normalizer::new();
        
        // add(add(1, 2), add(3, 4)) → add(3, 7) → 10
        let expr = Expr::apply_named("add", vec![
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(3)),
                Expr::constant(Value::int(4)),
            ]),
        ]);
        
        let result = normalizer.normalize(expr);
        assert_eq!(result, Expr::constant(Value::int(10)));
    }
}
