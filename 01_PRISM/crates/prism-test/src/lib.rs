//! PRISM Integration Tests.
//!
//! End-to-end tests wiring together all 4 adapter crates
//! (prism-crypto, prism-entropy, prism-storage, prism-detection)
//! with the core domain logic (prism-core).
//!
//! Tests use REAL Dilithium-3 signatures — not mocks.

#[cfg(test)]
mod cape_tests;
#[cfg(test)]
mod eacd_tests;
#[cfg(test)]
mod mpcv_tests;
#[cfg(test)]
mod amis_tests;
#[cfg(test)]
mod full_pipeline_tests;
#[cfg(test)]
mod stqc_prism_tests;
#[cfg(test)]
mod stqc_security_tests;
