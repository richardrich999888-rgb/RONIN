//! Verification channel port trait for CCVL.
//!
//! External verification channels (C2PA parsers, watermark detectors) are
//! accessed through this trait interface. Core CCVL logic never imports
//! external crates — everything is injected via this port.

use crate::types::{ChannelSignal, ChannelType};

/// Port trait for a verification channel.
///
/// Implementations:
/// - `ProvenanceChannel`: reads C2PA manifest from content bytes
/// - `WatermarkChannel`: calls SynthID / StableSig / TreeRing APIs
/// - `DetectionChannel`: wraps the EACD `DetectionPort`
///
/// In tests, mock implementations are used without any external dependencies.
pub trait VerificationChannel: Send + Sync {
    /// Returns the type of channel this adapter provides.
    fn channel_type(&self) -> ChannelType;

    /// Analyzes content and returns a channel signal.
    ///
    /// # Arguments
    /// * `content` - Raw bytes of the content to analyze
    /// * `timestamp` - Monotonic timestamp to embed in the signal
    ///
    /// # Returns
    /// A `ChannelSignal` with the channel's determination. Must handle errors
    /// gracefully by returning an `Absent` or `Uncertain` signal, never panicking.
    fn analyze(&self, content: &[u8], timestamp: u64) -> ChannelSignal;

    /// Checks if the channel's backend service is healthy.
    ///
    /// Returns `true` if the channel can produce usable signals.
    /// For static channels (e.g., C2PA embedded manifest), always returns `true`.
    fn health_check(&self) -> bool;
}

/// A no-op channel that always returns `Absent`.
///
/// Used in tests and when a channel is not configured.
pub struct AbsentChannel {
    channel_type: ChannelType,
}

impl AbsentChannel {
    /// Creates an absent channel for the given type.
    pub fn new(channel_type: ChannelType) -> Self {
        Self { channel_type }
    }
}

impl VerificationChannel for AbsentChannel {
    fn channel_type(&self) -> ChannelType {
        self.channel_type.clone()
    }

    fn analyze(&self, _content: &[u8], timestamp: u64) -> ChannelSignal {
        ChannelSignal::absent(self.channel_type.clone(), timestamp)
    }

    fn health_check(&self) -> bool {
        true
    }
}
