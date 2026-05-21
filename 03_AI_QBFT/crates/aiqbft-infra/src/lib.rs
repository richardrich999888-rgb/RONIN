//! AI-QBFT Infrastructure Adapter crate.
//!
//! Implements the remaining port traits from `aiqbft-core::ports`:
//!
//! - [`ClockPort`] — Real system clock + controllable test clock
//! - [`NetworkPort`] — In-memory channel network for testing
//! - [`AIServicePort`] — Mock AI reputation service

pub mod ai_service;
pub mod clock;
pub mod network;
