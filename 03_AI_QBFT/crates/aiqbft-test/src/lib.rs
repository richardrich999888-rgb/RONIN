//! # aiqbft-test
//!
//! Integration and property tests for the AI-QBFT consensus protocol.
//!
//! ## Modules
//!
//! - [`deterministic_net`] — In-memory deterministic network simulator.
//! - [`byzantine_sim`] — Byzantine behavior injection framework.
//! - [`scenarios`] — Pre-built integration test scenarios (IT-01 through IT-08).

pub mod adversarial;
pub mod byzantine_sim;
pub mod deterministic_net;
pub mod distributed;
pub mod runner;
pub mod scenarios;
pub mod stqc_qbft_tests;
