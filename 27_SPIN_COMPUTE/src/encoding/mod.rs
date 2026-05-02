//! # Encoding Module
//!
//! Data format conversions for SPIN states.

pub mod binary;
pub mod numeric;

pub use binary::{encode_bytes, decode_bytes};
pub use numeric::{encode_u32, decode_u32, encode_f64, decode_f64};
