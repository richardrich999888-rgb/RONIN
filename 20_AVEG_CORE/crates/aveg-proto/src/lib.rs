//! AVEG Protocol Definitions
//!
//! This crate contains the wire format definitions for AVEG messages.
//! Generated from Protocol Buffers for efficient serialization.

// Include the generated protobuf code
// The prost generates VectorImpulse, ImpulseResponse, OpCode, ResultCode directly
include!(concat!(env!("OUT_DIR"), "/aveg.impulse.rs"));

// Re-export all generated types (they are flat in the generated file)
// VectorImpulse, ImpulseResponse, OpCode, ResultCode are now public
