// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Content Addressing for AXIOM
//
// AXIOM uses BLAKE3 cryptographic hashing for content addressing.
// All expressions are hashed after normalization to enable semantic
// cache matching - semantically equivalent expressions have identical hashes.

use blake3::{Hash, Hasher};
use serde::{Deserialize, Serialize};
use std::fmt;

/// 32-byte content hash using BLAKE3
///
/// ContentHash is the key type for AXIOM's content-addressed storage.
/// Two expressions with the same ContentHash are guaranteed to produce
/// the same result (given deterministic evaluation).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Create a ContentHash from raw bytes
    pub fn from_bytes(data: &[u8]) -> Self {
        ContentHash(blake3::hash(data).into())
    }

    /// Create a ContentHash from a BLAKE3 Hash
    pub fn from_hash(hash: Hash) -> Self {
        ContentHash(hash.into())
    }

    /// Get the raw bytes of this hash
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Create a zero hash (used as placeholder)
    pub fn zero() -> Self {
        ContentHash([0u8; 32])
    }

    /// Check if this is the zero hash
    pub fn is_zero(&self) -> bool {
        self.0 == [0u8; 32]
    }

    /// Create from hex string
    pub fn from_hex(s: &str) -> Result<Self, hex::FromHexError> {
        let mut bytes = [0u8; 32];
        hex::decode_to_slice(s, &mut bytes)?;
        Ok(ContentHash(bytes))
    }

    /// Convert to hex string
    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    /// Get first 8 bytes as u64 (for quick comparisons)
    pub fn prefix_u64(&self) -> u64 {
        u64::from_le_bytes(self.0[0..8].try_into().unwrap())
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({})", self.to_hex_short())
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex_short())
    }
}

impl ContentHash {
    /// Get a shortened hex representation (first 16 chars)
    pub fn to_hex_short(&self) -> String {
        format!("{}...", &self.to_hex()[..16])
    }
}

impl From<&str> for ContentHash {
    fn from(s: &str) -> Self {
        ContentHash::from_bytes(s.as_bytes())
    }
}

impl From<&[u8]> for ContentHash {
    fn from(bytes: &[u8]) -> Self {
        ContentHash::from_bytes(bytes)
    }
}

/// Hasher for building content hashes incrementally
///
/// Used for hashing complex expressions where we need to
/// combine multiple components in a deterministic order.
pub struct ContentHasher {
    hasher: Hasher,
}

impl ContentHasher {
    /// Create a new hasher
    pub fn new() -> Self {
        ContentHasher {
            hasher: Hasher::new(),
        }
    }

    /// Update with raw bytes
    pub fn update(&mut self, data: &[u8]) -> &mut Self {
        self.hasher.update(data);
        self
    }

    /// Update with a string (prefixed with length)
    pub fn update_string(&mut self, s: &str) -> &mut Self {
        let len = s.len() as u64;
        self.hasher.update(&len.to_le_bytes());
        self.hasher.update(s.as_bytes());
        self
    }

    /// Update with a u64
    pub fn update_u64(&mut self, v: u64) -> &mut Self {
        self.hasher.update(&v.to_le_bytes());
        self
    }

    /// Update with an i64
    pub fn update_i64(&mut self, v: i64) -> &mut Self {
        self.hasher.update(&v.to_le_bytes());
        self
    }

    /// Update with a f64 (using canonical bit representation)
    pub fn update_f64(&mut self, v: f64) -> &mut Self {
        // Normalize special values for determinism
        let bits = if v.is_nan() {
            f64::NAN.to_bits()
        } else if v == 0.0 {
            0u64 // Normalize -0.0 to +0.0
        } else {
            v.to_bits()
        };
        self.hasher.update(&bits.to_le_bytes());
        self
    }

    /// Update with another ContentHash
    pub fn update_hash(&mut self, hash: &ContentHash) -> &mut Self {
        self.hasher.update(hash.as_bytes());
        self
    }

    /// Update with a tag byte (for type discrimination)
    pub fn update_tag(&mut self, tag: u8) -> &mut Self {
        self.hasher.update(&[tag]);
        self
    }

    /// Finalize and return the ContentHash
    pub fn finalize(self) -> ContentHash {
        ContentHash::from_hash(self.hasher.finalize())
    }
}

impl Default for ContentHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Hash an expression to a ContentHash
///
/// This function computes a deterministic hash of an expression.
/// The hash is computed recursively, combining:
/// - A tag byte for the expression variant
/// - The hashes of all sub-expressions
/// - Any literal values
///
/// # Important
///
/// For semantic caching, expressions should be normalized BEFORE hashing.
/// Two semantically equivalent but syntactically different expressions
/// will only have the same hash if they normalize to the same form.
pub fn hash_expr(expr: &crate::expr::Expr) -> ContentHash {
    use crate::expr::Expr;
    use crate::value::Value;

    let mut hasher = ContentHasher::new();

    match expr {
        Expr::Const(value) => {
            hasher.update_tag(0x01);
            hash_value_into(&mut hasher, value);
        }
        Expr::Ref(hash) => {
            hasher.update_tag(0x02);
            hasher.update_hash(hash);
        }
        Expr::Apply { function, args } => {
            hasher.update_tag(0x03);
            hasher.update_hash(function);
            hasher.update_u64(args.len() as u64);
            for arg in args {
                let arg_hash = hash_expr(arg);
                hasher.update_hash(&arg_hash);
            }
        }
        Expr::Compose { outer, inner } => {
            hasher.update_tag(0x04);
            let outer_hash = hash_expr(outer);
            let inner_hash = hash_expr(inner);
            hasher.update_hash(&outer_hash);
            hasher.update_hash(&inner_hash);
        }
        Expr::Par(exprs) => {
            hasher.update_tag(0x05);
            hasher.update_u64(exprs.len() as u64);
            // Sort by hash for deterministic ordering
            let mut hashes: Vec<ContentHash> = exprs.iter().map(hash_expr).collect();
            hashes.sort_by_key(|h| h.prefix_u64());
            for h in &hashes {
                hasher.update_hash(h);
            }
        }
        Expr::Cond { condition, consequent, alternative } => {
            hasher.update_tag(0x06);
            let cond_hash = hash_expr(condition);
            let cons_hash = hash_expr(consequent);
            let alt_hash = hash_expr(alternative);
            hasher.update_hash(&cond_hash);
            hasher.update_hash(&cons_hash);
            hasher.update_hash(&alt_hash);
        }
        Expr::Fold { function, init, collection } => {
            hasher.update_tag(0x07);
            hasher.update_hash(function);
            let init_hash = hash_expr(init);
            let coll_hash = hash_expr(collection);
            hasher.update_hash(&init_hash);
            hasher.update_hash(&coll_hash);
        }
        Expr::Let { name, value, body } => {
            hasher.update_tag(0x08);
            hasher.update_string(name);
            let value_hash = hash_expr(value);
            let body_hash = hash_expr(body);
            hasher.update_hash(&value_hash);
            hasher.update_hash(&body_hash);
        }
        Expr::Var(name) => {
            hasher.update_tag(0x09);
            hasher.update_string(name);
        }
        Expr::Identity => {
            hasher.update_tag(0x0A);
        }
    }

    hasher.finalize()
}

/// Hash a value into a ContentHasher
fn hash_value_into(hasher: &mut ContentHasher, value: &crate::value::Value) {
    use crate::value::Value;

    match value {
        Value::Null => {
            hasher.update_tag(0x10);
        }
        Value::Bool(b) => {
            hasher.update_tag(0x11);
            hasher.update(&[if *b { 1 } else { 0 }]);
        }
        Value::Int(i) => {
            hasher.update_tag(0x12);
            hasher.update_i64(*i);
        }
        Value::Float(f) => {
            hasher.update_tag(0x13);
            hasher.update_f64(f.0);
        }
        Value::String(s) => {
            hasher.update_tag(0x14);
            hasher.update_string(s);
        }
        Value::Bytes(b) => {
            hasher.update_tag(0x15);
            hasher.update_u64(b.len() as u64);
            hasher.update(b);
        }
        Value::Array(arr) => {
            hasher.update_tag(0x16);
            hasher.update_u64(arr.len() as u64);
            for item in arr {
                hash_value_into(hasher, item);
            }
        }
        Value::Object(obj) => {
            hasher.update_tag(0x17);
            hasher.update_u64(obj.len() as u64);
            // BTreeMap is already sorted by key
            for (k, v) in obj {
                hasher.update_string(k);
                hash_value_into(hasher, v);
            }
        }
    }
}

/// Hash a value to a ContentHash
pub fn hash_value(value: &crate::value::Value) -> ContentHash {
    let mut hasher = ContentHasher::new();
    hash_value_into(&mut hasher, value);
    hasher.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;
    use crate::value::Value;

    #[test]
    fn test_content_hash_determinism() {
        let h1 = ContentHash::from_bytes(b"hello world");
        let h2 = ContentHash::from_bytes(b"hello world");
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_content_hash_different_inputs() {
        let h1 = ContentHash::from_bytes(b"hello");
        let h2 = ContentHash::from_bytes(b"world");
        assert_ne!(h1, h2);
    }

    #[test]
    fn test_expr_hash_determinism() {
        let expr = Expr::apply_named("add", vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        
        let h1 = hash_expr(&expr);
        let h2 = hash_expr(&expr);
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_different_exprs_different_hash() {
        let expr1 = Expr::constant(Value::int(1));
        let expr2 = Expr::constant(Value::int(2));
        
        assert_ne!(hash_expr(&expr1), hash_expr(&expr2));
    }

    #[test]
    fn test_par_order_independence() {
        // Par expressions should hash the same regardless of order
        let par1 = Expr::par(vec![
            Expr::constant(Value::int(1)),
            Expr::constant(Value::int(2)),
        ]);
        let par2 = Expr::par(vec![
            Expr::constant(Value::int(2)),
            Expr::constant(Value::int(1)),
        ]);
        
        // After sorting, they should be equal
        assert_eq!(hash_expr(&par1), hash_expr(&par2));
    }

    #[test]
    fn test_hex_roundtrip() {
        let h = ContentHash::from_bytes(b"test data");
        let hex = h.to_hex();
        let h2 = ContentHash::from_hex(&hex).unwrap();
        assert_eq!(h, h2);
    }

    #[test]
    fn test_value_hash() {
        let v1 = Value::int(42);
        let v2 = Value::int(42);
        assert_eq!(hash_value(&v1), hash_value(&v2));
        
        let v3 = Value::int(43);
        assert_ne!(hash_value(&v1), hash_value(&v3));
    }
}
