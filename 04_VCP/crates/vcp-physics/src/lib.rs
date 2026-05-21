//! VCP Physics Verification Layer.
//!
//! Grounds AI computation verification in the laws of physics.
//! Provides six verification layers:
//!
//! 1. **Landauer** — Second Law of Thermodynamics energy floor
//! 2. **Margolus-Levitin** — Computation rate ceiling
//! 3. **Thermodynamic** — Power profile signatures
//! 4. **Entropy Arrow** — Monotonic entropy verification
//! 5. **Bekenstein** — Model capacity bounds
//! 6. **Shannon** — Minimum proof size bounds
//!
//! Combined via `stack::verify_physics_stack` for composite verification.

pub mod bekenstein;
pub mod constants;
pub mod energy_monitor;
pub mod entropy_arrow;
pub mod errors;
pub mod landauer;
pub mod margolus_levitin;
pub mod shannon;
pub mod stack;
pub mod thermodynamic;

// Re-export key types
pub use errors::PhysicsError;
pub use landauer::{LBCCResult, LandauerCertificate, LandauerConfig};
pub use margolus_levitin::RateConsistencyResult;
pub use stack::{PhysicsStackInput, PhysicsVerificationResult};
