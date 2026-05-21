//! Port traits for SCAPE stream sources and sinks.
//!
//! External stream data sources (cameras, microphones, network sockets) and
//! sinks (alert dispatchers) are accessed through these trait interfaces.
//! Core SCAPE logic never imports external crates.

use crate::types::{CpcFragment, DeepfakeAlert, ScapeError, StreamCpc};
use prism_types::crypto::DilithiumSignature;

/// Port for a stream fragment signer.
///
/// Wraps Dilithium-3 signing for CPC fragments.
/// Implementations: real Dilithium-3 (prism-crypto), mock in tests.
pub trait FragmentSigner: Send + Sync {
    /// Signs the canonical bytes of a CPC fragment.
    fn sign_fragment(&self, canonical_bytes: &[u8]) -> Result<DilithiumSignature, ScapeError>;
}

/// Port for the real-time alert dispatcher.
///
/// Called whenever SCAPE detects a deepfake alert.
/// Implementations: webhook, gRPC push, in-memory queue (tests).
pub trait AlertDispatcher: Send + Sync {
    /// Dispatches a deepfake alert.
    fn dispatch(&self, alert: &DeepfakeAlert);
}

/// Port for writing a completed `StreamCpc` certificate.
///
/// Called by `ScapeEngine::finalize()`.
pub trait StreamCpcSink: Send + Sync {
    /// Writes the completed stream certificate.
    fn write_cpc(&self, cpc: &StreamCpc) -> Result<(), String>;
}

/// A no-op fragment signer that returns an empty signature.
///
/// Used when `sign_fragments = false` or in tests.
pub struct NoOpSigner;

impl FragmentSigner for NoOpSigner {
    fn sign_fragment(&self, _: &[u8]) -> Result<DilithiumSignature, ScapeError> {
        Ok(DilithiumSignature::empty())
    }
}

/// A mock signer that XOR-accumulates bytes as a "signature".
///
/// NOT cryptographically secure — for unit tests only.
pub struct MockFragmentSigner;

impl FragmentSigner for MockFragmentSigner {
    fn sign_fragment(&self, canonical_bytes: &[u8]) -> Result<DilithiumSignature, ScapeError> {
        let mut hash = [0u8; 32];
        for (i, &b) in canonical_bytes.iter().enumerate() {
            hash[i % 32] ^= b;
        }
        let mut bytes = vec![0xABu8, 0xCD];
        bytes.extend_from_slice(&hash);
        Ok(DilithiumSignature::new(bytes))
    }
}

/// A no-op alert dispatcher (does nothing).
pub struct NoOpDispatcher;
impl AlertDispatcher for NoOpDispatcher {
    fn dispatch(&self, _alert: &DeepfakeAlert) {}
}

/// A collecting alert dispatcher that stores alerts for test inspection.
pub struct CollectingDispatcher {
    pub alerts: std::sync::Mutex<Vec<DeepfakeAlert>>,
}

impl CollectingDispatcher {
    pub fn new() -> Self {
        Self { alerts: std::sync::Mutex::new(Vec::new()) }
    }

    pub fn alert_count(&self) -> usize {
        self.alerts.lock().unwrap().len()
    }

    pub fn last_alert(&self) -> Option<DeepfakeAlert> {
        self.alerts.lock().unwrap().last().cloned()
    }
}

impl AlertDispatcher for CollectingDispatcher {
    fn dispatch(&self, alert: &DeepfakeAlert) {
        self.alerts.lock().unwrap().push(alert.clone());
    }
}
