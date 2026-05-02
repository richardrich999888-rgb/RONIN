//! VCP Wire Protocol — framing, message types, CBOR codec, version negotiation.
//!
//! Implements the VCP binary wire protocol for transmitting verification
//! proofs, challenges, and audit records between agents and verifiers.
//!
//! ## Frame Format
//!
//! ```text
//! [magic:4][version:2][msg_type:2][msg_id:16][payload_len:4][payload:N][checksum:4]
//! ```

pub mod codec;
pub mod errors;
pub mod frame;
pub mod messages;
pub mod version;

pub use errors::WireError;
pub use frame::VCPFrame;
