//! Core types for the CCVL (Cross-Channel Verification Logic) mechanism.
//!
//! CCVL solves the "Integrity Clash" problem formally proven in:
//! "Authenticated Contradictions from Desynchronized Provenance and Watermarking"
//! (arXiv 2603.02378, March 2026).
//!
//! A file can simultaneously carry a valid C2PA manifest asserting "human authored"
//! AND a valid SynthID watermark asserting "AI generated" — both verify correctly.
//! CCVL is the first system to detect and resolve this contradiction.

/// Which independent verification channel produced a signal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ChannelType {
    /// C2PA manifest provenance claim (what the creator declared).
    Provenance,
    /// EACD entropy analysis result (what the content IS, information-theoretically).
    Detection,
    /// External watermark detection result (SynthID, StableSig, etc.).
    Watermark,
}

/// The determination made by a single verification channel.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ContentDetermination {
    /// Channel asserts this content is human-created / natural origin.
    Human,
    /// Channel asserts this content is AI-generated.
    AiGenerated,
    /// Channel cannot determine with sufficient confidence.
    Uncertain,
    /// Channel has no applicable data (no C2PA manifest, no watermark, etc.).
    Absent,
}

/// Raw evidence from a channel — channel-specific serialized payload.
///
/// Kept as opaque bytes to avoid coupling the CCVL logic to specific
/// channel implementations. Stored in the audit record for legal admissibility.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelEvidence(pub Vec<u8>);

impl ChannelEvidence {
    /// Creates channel evidence from raw bytes.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Creates empty evidence (for absent channels).
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// Returns the raw bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

/// A verification signal from one independent channel.
///
/// Each channel operates independently — that's the root cause of the Integrity Clash.
/// CCVL ingests signals from all three channels and resolves contradictions.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSignal {
    /// Which channel produced this signal.
    pub channel: ChannelType,
    /// The channel's content determination.
    pub determination: ContentDetermination,
    /// Confidence in the determination \[0.0, 1.0\]. 0 = no confidence, 1 = certain.
    pub confidence: f64,
    /// Raw channel-specific evidence (stored in audit trail).
    pub evidence: ChannelEvidence,
    /// Monotonic timestamp when this signal was produced (milliseconds since epoch).
    pub timestamp: u64,
}

impl ChannelSignal {
    /// Creates a new channel signal.
    pub fn new(
        channel: ChannelType,
        determination: ContentDetermination,
        confidence: f64,
        evidence: ChannelEvidence,
        timestamp: u64,
    ) -> Self {
        Self {
            channel,
            determination,
            confidence: confidence.clamp(0.0, 1.0),
            evidence,
            timestamp,
        }
    }

    /// Creates an "absent" signal for a channel that has no data.
    pub fn absent(channel: ChannelType, timestamp: u64) -> Self {
        Self {
            channel,
            determination: ContentDetermination::Absent,
            confidence: 1.0, // confident that nothing is present
            evidence: ChannelEvidence::empty(),
            timestamp,
        }
    }
}

/// The type of anomaly detected when channels disagree unexpectedly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnomalyType {
    /// Watermark signal present but EACD says natural content.
    /// Possible adversarial watermark injection / spoofing attack.
    PossibleWatermarkSpoofing,
    /// EACD detected AI but watermark is absent.
    /// Possible watermark removal attack (UnMarker / adversarial perturbation).
    PossibleWatermarkRemoval,
    /// All three channels actively disagree with each other.
    /// Highly suspicious — may indicate coordinated manipulation.
    TripleDisagreement,
}

/// The CCVL verdict produced after cross-channel resolution.
///
/// Priority ordering for resolution:
/// 1. EACD detection is ground truth for *what the content IS*
/// 2. Provenance is ground truth for *what the creator DECLARED*
/// 3. Watermark is supplementary evidence
///
/// When EACD and Provenance disagree → `IntegrityClash` (the most important verdict).
#[derive(Debug, Clone, PartialEq)]
pub enum CcvlVerdict {
    /// All channels agree: content is human-created and properly authenticated.
    VerifiedAuthentic {
        /// Aggregate confidence across agreeing channels.
        confidence: f64,
    },

    /// All channels agree: content is AI-generated and properly labeled.
    VerifiedSynthetic {
        /// Aggregate confidence across agreeing channels.
        confidence: f64,
    },

    /// Provenance claims human, but EACD detection and/or watermark say AI.
    ///
    /// This is the **Integrity Clash** case — someone lied or the metadata was laundered.
    /// This verdict is the primary patentable contribution of CCVL.
    IntegrityClash {
        /// What the C2PA manifest claimed.
        provenance_claim: ContentDetermination,
        /// What EACD detected from raw content bytes.
        detection_result: ContentDetermination,
        /// What the watermark scanner found.
        watermark_result: ContentDetermination,
        /// Aggregate confidence in the clash determination.
        confidence: f64,
    },

    /// Channels partially agree but some are absent or uncertain.
    PartialVerification {
        /// Which channels produced the matching determination.
        agreeing_channels: Vec<ChannelType>,
        /// The agreed-upon determination.
        determination: ContentDetermination,
        /// Aggregate confidence (lower because some channels are absent).
        confidence: f64,
    },

    /// Channels actively contradict each other in an unexpected pattern
    /// that does not fit the standard Integrity Clash template.
    /// (e.g., EACD says natural but watermark says AI — possible spoofing attack)
    AnomalousConflict {
        /// All input signals for forensic analysis.
        signals: Vec<ChannelSignal>,
        /// Type of anomaly detected.
        anomaly_type: AnomalyType,
    },

    /// Insufficient data from all channels to make any determination.
    Indeterminate,
}

impl CcvlVerdict {
    /// Returns a human-readable label for this verdict.
    pub fn label(&self) -> &'static str {
        match self {
            Self::VerifiedAuthentic { .. } => "VERIFIED_AUTHENTIC",
            Self::VerifiedSynthetic { .. } => "VERIFIED_SYNTHETIC",
            Self::IntegrityClash { .. } => "INTEGRITY_CLASH",
            Self::PartialVerification { .. } => "PARTIAL_VERIFICATION",
            Self::AnomalousConflict { .. } => "ANOMALOUS_CONFLICT",
            Self::Indeterminate => "INDETERMINATE",
        }
    }

    /// Returns true if this verdict indicates a deceptive provenance claim.
    pub fn is_deceptive(&self) -> bool {
        matches!(self, Self::IntegrityClash { .. })
    }

    /// Returns true if this verdict indicates a potential attack.
    pub fn is_anomalous(&self) -> bool {
        matches!(self, Self::AnomalousConflict { .. })
    }

    /// Returns the aggregate confidence, if applicable.
    pub fn confidence(&self) -> Option<f64> {
        match self {
            Self::VerifiedAuthentic { confidence }
            | Self::VerifiedSynthetic { confidence }
            | Self::IntegrityClash { confidence, .. }
            | Self::PartialVerification { confidence, .. } => Some(*confidence),
            _ => None,
        }
    }
}

/// Which resolution rule was applied by the `ConflictResolver`.
///
/// Stored in audit records to explain *why* a verdict was reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionRule {
    /// All three channels agreed.
    UnanimousAgreement,
    /// Provenance and Detection agreed, Watermark absent/uncertain.
    TwoChannelAgreement,
    /// EACD overrode Provenance claim (EACD confidence above threshold).
    EacdOverride,
    /// Provenance and EACD disagree → Integrity Clash detected.
    IntegrityClashDetected,
    /// Unexpected channel disagreement pattern → Anomaly flagged.
    AnomalyDetected,
    /// All channels absent or uncertain.
    InsufficientEvidence,
    /// Partial agreement with one absent channel.
    PartialAgreement,
}
