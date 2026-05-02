// Copyright 2024 Katta Naga Sri Ganesh, SYNTRIASS Labs Private Limited
// SPDX-License-Identifier: Apache-2.0
//
// Value types for AXIOM expressions

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Represents a value in the AXIOM system.
///
/// Values are the leaves of the expression tree and can be:
/// - Primitives (null, bool, int, float, string, bytes)
/// - Collections (array, object)
///
/// All values are immutable and can be serialized for hashing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Value {
    /// Null/None value
    Null,
    
    /// Boolean value
    Bool(bool),
    
    /// Signed 64-bit integer
    Int(i64),
    
    /// 64-bit floating point
    Float(OrderedFloat),
    
    /// UTF-8 string
    String(String),
    
    /// Raw bytes
    Bytes(Vec<u8>),
    
    /// Ordered array of values
    Array(Vec<Value>),
    
    /// Ordered map of string keys to values
    /// Using BTreeMap for deterministic ordering
    Object(BTreeMap<String, Value>),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Bytes(a), Value::Bytes(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl std::hash::Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            Value::Null => {}
            Value::Bool(b) => b.hash(state),
            Value::Int(i) => i.hash(state),
            Value::Float(f) => f.hash(state),
            Value::String(s) => s.hash(state),
            Value::Bytes(b) => b.hash(state),
            Value::Array(a) => {
                a.len().hash(state);
                for item in a {
                    item.hash(state);
                }
            }
            Value::Object(o) => {
                o.len().hash(state);
                for (k, v) in o {
                    k.hash(state);
                    v.hash(state);
                }
            }
        }
    }
}

/// Wrapper for f64 that implements Eq and Hash for deterministic behavior.
/// NaN values are normalized to a canonical representation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct OrderedFloat(pub f64);

impl PartialEq for OrderedFloat {
    fn eq(&self, other: &Self) -> bool {
        // Treat all NaNs as equal
        if self.0.is_nan() && other.0.is_nan() {
            return true;
        }
        // Treat +0.0 and -0.0 as equal
        if self.0 == 0.0 && other.0 == 0.0 {
            return true;
        }
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for OrderedFloat {}

impl std::hash::Hash for OrderedFloat {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // Normalize NaN to a canonical representation
        let bits = if self.0.is_nan() {
            f64::NAN.to_bits()
        } else if self.0 == 0.0 {
            0u64 // Normalize -0.0 to +0.0
        } else {
            self.0.to_bits()
        };
        bits.hash(state);
    }
}

impl From<f64> for OrderedFloat {
    fn from(v: f64) -> Self {
        OrderedFloat(v)
    }
}

impl From<OrderedFloat> for f64 {
    fn from(v: OrderedFloat) -> Self {
        v.0
    }
}

impl Value {
    /// Create an integer value
    pub fn int(v: i64) -> Self {
        Value::Int(v)
    }

    /// Create a float value
    pub fn float(v: f64) -> Self {
        Value::Float(OrderedFloat(v))
    }

    /// Create a string value
    pub fn string(v: impl Into<String>) -> Self {
        Value::String(v.into())
    }

    /// Create a boolean value
    pub fn bool(v: bool) -> Self {
        Value::Bool(v)
    }

    /// Create a null value
    pub fn null() -> Self {
        Value::Null
    }

    /// Create an array value
    pub fn array(v: Vec<Value>) -> Self {
        Value::Array(v)
    }

    /// Create an object value
    pub fn object(v: BTreeMap<String, Value>) -> Self {
        Value::Object(v)
    }

    /// Check if value is null
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Try to get as integer
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }

    /// Try to get as float
    pub fn as_float(&self) -> Option<f64> {
        match self {
            Value::Float(v) => Some(v.0),
            _ => None,
        }
    }

    /// Try to get as string
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(v) => Some(v),
            _ => None,
        }
    }

    /// Try to get as boolean
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(v) => Some(*v),
            _ => None,
        }
    }

    /// Get the type name of this value
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Int(_) => "int",
            Value::Float(_) => "float",
            Value::String(_) => "string",
            Value::Bytes(_) => "bytes",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(v) => write!(f, "{}", v),
            Value::Int(v) => write!(f, "{}", v),
            Value::Float(v) => write!(f, "{}", v.0),
            Value::String(v) => write!(f, "\"{}\"", v),
            Value::Bytes(v) => write!(f, "<{} bytes>", v.len()),
            Value::Array(v) => {
                write!(f, "[")?;
                for (i, item) in v.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
            Value::Object(v) => {
                write!(f, "{{")?;
                for (i, (k, val)) in v.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "\"{}\": {}", k, val)?;
                }
                write!(f, "}}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_value_equality() {
        assert_eq!(Value::Int(42), Value::Int(42));
        assert_ne!(Value::Int(42), Value::Int(43));
        assert_eq!(Value::string("hello"), Value::string("hello"));
    }

    #[test]
    fn test_ordered_float() {
        // NaN equality
        let nan1 = OrderedFloat(f64::NAN);
        let nan2 = OrderedFloat(f64::NAN);
        assert_eq!(nan1, nan2);

        // Zero equality
        let pos_zero = OrderedFloat(0.0);
        let neg_zero = OrderedFloat(-0.0);
        assert_eq!(pos_zero, neg_zero);
    }

    #[test]
    fn test_value_display() {
        assert_eq!(format!("{}", Value::Int(42)), "42");
        assert_eq!(format!("{}", Value::string("hello")), "\"hello\"");
        assert_eq!(format!("{}", Value::null()), "null");
    }
}
