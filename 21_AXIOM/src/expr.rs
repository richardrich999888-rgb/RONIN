// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Expression AST for AXIOM
//
// The expression algebra is the foundation of AXIOM's computation model.
// All computations are represented as expressions that can be normalized,
// content-addressed, and cached.

use serde::{Deserialize, Serialize};
use crate::value::Value;
use crate::hash::ContentHash;

/// Function identifier - content hash of the function definition
pub type FnHash = ContentHash;

/// Expression in the AXIOM algebra
///
/// Every computation can be represented as an algebraic expression.
/// Expressions are immutable and can be normalized to canonical form.
///
/// # Variants
///
/// - `Const(Value)` - Literal constant value
/// - `Ref(ContentHash)` - Reference to a cached computation result
/// - `Apply(FnHash, Vec<Expr>)` - Function application
/// - `Compose(Box<Expr>, Box<Expr>)` - Sequential composition (f . g)
/// - `Par(Vec<Expr>)` - Parallel composition (independent expressions)
/// - `Cond(Box<Expr>, Box<Expr>, Box<Expr>)` - Conditional (if-then-else)
/// - `Fold(FnHash, Box<Expr>, Box<Expr>)` - Reduction/fold over collection
/// - `Let(String, Box<Expr>, Box<Expr>)` - Local binding
/// - `Var(String)` - Variable reference
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Expr {
    /// Constant value
    Const(Value),
    
    /// Reference to cached result by content hash
    Ref(ContentHash),
    
    /// Function application: fn(arg1, arg2, ...)
    Apply {
        /// Function identifier (content hash of function definition)
        function: FnHash,
        /// Arguments to the function
        args: Vec<Expr>,
    },
    
    /// Sequential composition: first compute inner, then outer
    /// Represents: outer(inner(x))
    Compose {
        outer: Box<Expr>,
        inner: Box<Expr>,
    },
    
    /// Parallel composition: compute all expressions independently
    /// Can be executed in parallel
    Par(Vec<Expr>),
    
    /// Conditional expression: if condition then consequent else alternative
    Cond {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternative: Box<Expr>,
    },
    
    /// Fold/reduce: fold(fn, init, collection)
    Fold {
        /// Folding function
        function: FnHash,
        /// Initial accumulator value
        init: Box<Expr>,
        /// Collection to fold over
        collection: Box<Expr>,
    },
    
    /// Local binding: let name = value in body
    Let {
        name: String,
        value: Box<Expr>,
        body: Box<Expr>,
    },
    
    /// Variable reference
    Var(String),
    
    /// Identity function (used in normalization)
    Identity,
}

impl Expr {
    /// Create a constant expression
    pub fn constant(value: Value) -> Self {
        Expr::Const(value)
    }

    /// Create a reference expression
    pub fn reference(hash: ContentHash) -> Self {
        Expr::Ref(hash)
    }

    /// Create a function application
    pub fn apply(function: impl Into<FnHash>, args: Vec<Expr>) -> Self {
        Expr::Apply {
            function: function.into(),
            args,
        }
    }

    /// Create a function application with a named function
    /// The function name is hashed to create a FnHash
    pub fn apply_named(name: &str, args: Vec<Expr>) -> Self {
        Expr::Apply {
            function: ContentHash::from_bytes(name.as_bytes()),
            args,
        }
    }

    /// Create a composition: outer(inner(x))
    pub fn compose(outer: Expr, inner: Expr) -> Self {
        Expr::Compose {
            outer: Box::new(outer),
            inner: Box::new(inner),
        }
    }

    /// Create a parallel composition
    pub fn par(exprs: Vec<Expr>) -> Self {
        Expr::Par(exprs)
    }

    /// Create a conditional expression
    pub fn cond(condition: Expr, consequent: Expr, alternative: Expr) -> Self {
        Expr::Cond {
            condition: Box::new(condition),
            consequent: Box::new(consequent),
            alternative: Box::new(alternative),
        }
    }

    /// Create a fold expression
    pub fn fold(function: FnHash, init: Expr, collection: Expr) -> Self {
        Expr::Fold {
            function,
            init: Box::new(init),
            collection: Box::new(collection),
        }
    }

    /// Create a let binding
    pub fn let_binding(name: impl Into<String>, value: Expr, body: Expr) -> Self {
        Expr::Let {
            name: name.into(),
            value: Box::new(value),
            body: Box::new(body),
        }
    }

    /// Create a variable reference
    pub fn var(name: impl Into<String>) -> Self {
        Expr::Var(name.into())
    }

    /// Create identity expression
    pub fn identity() -> Self {
        Expr::Identity
    }

    /// Check if this expression is a constant
    pub fn is_const(&self) -> bool {
        matches!(self, Expr::Const(_))
    }

    /// Check if this expression is identity
    pub fn is_identity(&self) -> bool {
        matches!(self, Expr::Identity)
    }

    /// Get the constant value if this is a Const expression
    pub fn as_const(&self) -> Option<&Value> {
        match self {
            Expr::Const(v) => Some(v),
            _ => None,
        }
    }

    /// Collect all free variables in this expression
    pub fn free_vars(&self) -> std::collections::HashSet<String> {
        use std::collections::HashSet;
        
        fn collect(expr: &Expr, bound: &HashSet<String>, free: &mut HashSet<String>) {
            match expr {
                Expr::Const(_) | Expr::Ref(_) | Expr::Identity => {}
                Expr::Var(name) => {
                    if !bound.contains(name) {
                        free.insert(name.clone());
                    }
                }
                Expr::Apply { args, .. } => {
                    for arg in args {
                        collect(arg, bound, free);
                    }
                }
                Expr::Compose { outer, inner } => {
                    collect(outer, bound, free);
                    collect(inner, bound, free);
                }
                Expr::Par(exprs) => {
                    for e in exprs {
                        collect(e, bound, free);
                    }
                }
                Expr::Cond { condition, consequent, alternative } => {
                    collect(condition, bound, free);
                    collect(consequent, bound, free);
                    collect(alternative, bound, free);
                }
                Expr::Fold { init, collection, .. } => {
                    collect(init, bound, free);
                    collect(collection, bound, free);
                }
                Expr::Let { name, value, body } => {
                    collect(value, bound, free);
                    let mut new_bound = bound.clone();
                    new_bound.insert(name.clone());
                    collect(body, &new_bound, free);
                }
            }
        }
        
        let mut free = HashSet::new();
        collect(self, &HashSet::new(), &mut free);
        free
    }

    /// Count the number of nodes in this expression tree
    pub fn node_count(&self) -> usize {
        match self {
            Expr::Const(_) | Expr::Ref(_) | Expr::Var(_) | Expr::Identity => 1,
            Expr::Apply { args, .. } => 1 + args.iter().map(|a| a.node_count()).sum::<usize>(),
            Expr::Compose { outer, inner } => 1 + outer.node_count() + inner.node_count(),
            Expr::Par(exprs) => 1 + exprs.iter().map(|e| e.node_count()).sum::<usize>(),
            Expr::Cond { condition, consequent, alternative } => {
                1 + condition.node_count() + consequent.node_count() + alternative.node_count()
            }
            Expr::Fold { init, collection, .. } => {
                1 + init.node_count() + collection.node_count()
            }
            Expr::Let { value, body, .. } => 1 + value.node_count() + body.node_count(),
        }
    }

    /// Get the depth of this expression tree
    pub fn depth(&self) -> usize {
        match self {
            Expr::Const(_) | Expr::Ref(_) | Expr::Var(_) | Expr::Identity => 1,
            Expr::Apply { args, .. } => {
                1 + args.iter().map(|a| a.depth()).max().unwrap_or(0)
            }
            Expr::Compose { outer, inner } => {
                1 + outer.depth().max(inner.depth())
            }
            Expr::Par(exprs) => {
                1 + exprs.iter().map(|e| e.depth()).max().unwrap_or(0)
            }
            Expr::Cond { condition, consequent, alternative } => {
                1 + condition.depth().max(consequent.depth()).max(alternative.depth())
            }
            Expr::Fold { init, collection, .. } => {
                1 + init.depth().max(collection.depth())
            }
            Expr::Let { value, body, .. } => 1 + value.depth().max(body.depth()),
        }
    }
}

impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Expr::Const(v) => write!(f, "{}", v),
            Expr::Ref(h) => write!(f, "ref({})", h),
            Expr::Apply { function, args } => {
                write!(f, "{}(", function)?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", arg)?;
                }
                write!(f, ")")
            }
            Expr::Compose { outer, inner } => write!(f, "({} ∘ {})", outer, inner),
            Expr::Par(exprs) => {
                write!(f, "par[")?;
                for (i, e) in exprs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", e)?;
                }
                write!(f, "]")
            }
            Expr::Cond { condition, consequent, alternative } => {
                write!(f, "if {} then {} else {}", condition, consequent, alternative)
            }
            Expr::Fold { function, init, collection } => {
                write!(f, "fold({}, {}, {})", function, init, collection)
            }
            Expr::Let { name, value, body } => {
                write!(f, "let {} = {} in {}", name, value, body)
            }
            Expr::Var(name) => write!(f, "{}", name),
            Expr::Identity => write!(f, "id"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_expr_construction() {
        let expr = Expr::constant(Value::int(42));
        assert!(expr.is_const());
        assert_eq!(expr.as_const(), Some(&Value::Int(42)));
    }

    #[test]
    fn test_apply_expression() {
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        assert!(!expr.is_const());
        assert_eq!(expr.node_count(), 3);
    }

    #[test]
    fn test_free_vars() {
        // let x = 1 in x + y
        let expr = Expr::let_binding(
            "x",
            Expr::constant(Value::int(1)),
            Expr::apply_named("add", vec![
                Expr::var("x"),
                Expr::var("y"),
            ]),
        );
        let free = expr.free_vars();
        assert!(free.contains("y"));
        assert!(!free.contains("x")); // x is bound
    }

    #[test]
    fn test_par_expression() {
        let expr = Expr::par(vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
            Expr::constant(Value::int(3)),
        ]);
        assert_eq!(expr.node_count(), 4); // par node + 3 children
    }

    #[test]
    fn test_compose_expression() {
        let expr = Expr::compose(
            Expr::apply_named("double", vec![Expr::identity()]),
            Expr::apply_named("add", vec![
                Expr::constant(Value::int(1)),
                Expr::constant(Value::int(2)),
            ]),
        );
        assert_eq!(expr.depth(), 3);
    }
}
