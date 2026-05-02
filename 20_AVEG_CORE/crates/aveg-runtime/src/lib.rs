//! AVEG Runtime - Safe API Layer
//!
//! This crate provides safe abstractions over the unsafe kernel primitives.

pub mod scheduler;

pub use scheduler::RoundRobinScheduler;
