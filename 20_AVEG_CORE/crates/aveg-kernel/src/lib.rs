//! AVEG Kernel - The "Unsafe" Core
//!
//! This crate provides the high-performance primitives for the SYNTRIASS AVEG engine:
//! - Zero-Copy Memory Arena (memory.rs)
//! - Impulse Reactor Event Loop (reactor.rs)
//! - Device Abstractions (device.rs)
//!
//! # Safety
//! This crate contains unsafe code that bypasses Rust's borrow checker for raw performance.
//! All unsafe operations are carefully audited and documented.

pub mod memory;
pub mod reactor;
pub mod device;

pub use memory::ZeroCopyArena;
pub use reactor::ImpulseReactor;
