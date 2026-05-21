//! Core types for SCAPE (Streaming Content Attestation with Progressive Entropy).
//!
//! SCAPE divides a live stream into configurable attestation windows, computes
//! EACD entropy analysis per window, chains fragments into a tamper-evident
//! Merkle chain, and fires real-time `DeepfakeAlert`s when AI content is detected.

use prism_types::crypto::{DilithiumSignature, Hash256};
use prism_types::entropy::AuthenticityEntropyScore;

/// Configuration for a SCAPE streaming attestation session.
#[derive(Debug, Clone)]
pub struct ScapeConfig {
    /// Window duration in milliseconds. Default: 1000 (1 second).
    ///
    /// At our benchmark latency of 1.4ms per EACD analysis, 1s windows
    /// are trivially feasible (latency budget < 0.2%).
    pub window_duration_ms: u64,
    /// Modality of the stream.
    pub modality: StreamModality,
    /// EACD score threshold for alert triggering.
    /// Score *below* this value triggers a Warning alert. Default: 0.3.
    pub alert_threshold: f64,
    /// Number of consecutive AI-detected windows before escalating to Critical.
    /// Default: 3.
    pub alert_window_count: u32,
    /// Whether to sign each fragment with Dilithium-3. Default: true.
    pub sign_fragments: bool,
}

impl Default for ScapeConfig {
    fn default() -> Self {
        Self {
            window_duration_ms: 1_000,
            modality: StreamModality::Video { fps: 30, width: 1920, height: 1080 },
            alert_threshold: 0.3,
            alert_window_count: 3,
            sign_fragments: true,
        }
    }
}

/// The modality of a live stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamModality {
    /// Video stream (e.g., live call, broadcast).
    Video { fps: u32, width: u32, height: u32 },
    /// Audio stream (e.g., phone call, podcast).
    Audio { sample_rate: u32, channels: u16 },
    /// Text stream (e.g., live transcript, collaborative document).
    Text { encoding: String },
}

impl StreamModality {
    /// Returns the equivalent `prism_types::content::Modality` for EACD analysis.
    pub fn to_prism_modality(&self) -> prism_types::content::Modality {
        match self {
            Self::Video { .. } => prism_types::content::Modality::Video,
            Self::Audio { .. } => prism_types::content::Modality::Audio,
            Self::Text { .. } => prism_types::content::Modality::Text,
        }
    }
}

/// A single attestation window from a live stream.
///
/// Each window corresponds to `window_duration_ms` of stream data.
/// Windows are numbered monotonically from 0.
#[derive(Debug, Clone)]
pub struct AttestationWindow {
    /// Monotonically increasing window index (0, 1, 2, ...).
    pub index: u64,
    /// SHA3-256 hash of the accumulated window bytes.
    pub content_hash: Hash256,
    /// EACD authenticity score for this window.
    pub eacd_result: AuthenticityEntropyScore,
    /// Hash of the previous window's fragment (None for window 0).
    /// Forms the Merkle chain: each window commits to all previous windows.
    pub previous_fragment_hash: Option<Hash256>,
    /// Wall-clock time of window start (relative to stream start, milliseconds).
    pub start_time_ms: u64,
    /// Actual duration of this window (may be less than config for final window).
    pub duration_ms: u64,
    /// Total bytes accumulated in this window.
    pub byte_count: usize,
}

/// A CPC fragment for one attestation window.
///
/// Fragments chain together (via `previous_fragment_hash`) to form a
/// tamper-evident Merkle chain for the entire stream.
#[derive(Debug, Clone)]
pub struct CpcFragment {
    /// The attestation window this fragment covers.
    pub window: AttestationWindow,
    /// Dilithium-3 signature over canonical fragment bytes (if signing enabled).
    pub signature: Option<DilithiumSignature>,
    /// SHA3-256 hash of this fragment — used as the chain link for the next fragment.
    pub fragment_hash: Hash256,
}

impl CpcFragment {
    /// Returns the EACD score from this fragment's window.
    pub fn eacd_score(&self) -> f64 {
        self.window.eacd_result.score
    }

    /// Returns true if this window's EACD score indicates AI content.
    pub fn is_ai_detected(&self, threshold: f64) -> bool {
        self.eacd_score() < threshold
    }
}

/// Alert emitted when deepfake is detected in a live stream.
#[derive(Debug, Clone)]
pub struct DeepfakeAlert {
    /// Index of the window that triggered the alert.
    pub trigger_window: u64,
    /// EACD score of the triggering window (below threshold).
    pub eacd_score: f64,
    /// Number of consecutive windows that have been AI-detected.
    pub consecutive_ai_windows: u32,
    /// Alert severity level.
    pub severity: AlertSeverity,
    /// Fragment chain up to the triggering window (forensic evidence).
    pub evidence_chain: Vec<CpcFragment>,
}

/// Severity of a deepfake alert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertSeverity {
    /// Single window AI-detected — could be a transient artefact.
    Warning,
    /// Multiple consecutive windows — pattern consistent with deepfake.
    High,
    /// Exceeds `alert_window_count` — confirmed deepfake stream signature.
    Critical,
}

/// Result of processing one chunk of stream data.
pub struct ChunkResult {
    /// Completed fragment, if a window boundary was crossed during this chunk.
    pub completed_fragment: Option<CpcFragment>,
    /// Alert, if AI was detected in the completed window.
    pub alert: Option<DeepfakeAlert>,
}

/// The complete attestation certificate for a finished stream.
///
/// Generated by `ScapeEngine::finalize()`. Contains:
/// - Merkle root of all fragment hashes
/// - Per-window EACD classifications
/// - Overall stream classification
/// - Dilithium-3 signature over the complete certificate
#[derive(Debug, Clone)]
pub struct StreamCpc {
    /// SHA3-256 Merkle root of all `fragment_hash` values (in order).
    pub merkle_root: Hash256,
    /// All fragments in order.
    pub fragments: Vec<CpcFragment>,
    /// Overall stream classification (majority vote across windows).
    pub overall_classification: prism_types::entropy::Classification,
    /// Total stream duration (sum of all window durations).
    pub total_duration_ms: u64,
    /// Stream modality.
    pub modality: StreamModality,
    /// Dilithium-3 signature over canonical StreamCpc bytes.
    pub signature: Option<DilithiumSignature>,
}

impl StreamCpc {
    /// Returns the count of AI-detected windows.
    pub fn ai_window_count(&self) -> usize {
        self.fragments.iter().filter(|f| {
            matches!(f.window.eacd_result.classification, prism_types::entropy::Classification::AiGenerated)
        }).count()
    }

    /// Returns the count of natural windows.
    pub fn natural_window_count(&self) -> usize {
        self.fragments.iter().filter(|f| {
            matches!(f.window.eacd_result.classification, prism_types::entropy::Classification::Natural)
        }).count()
    }
}

/// Cumulative stream statistics.
#[derive(Debug, Clone, Default)]
pub struct StreamStatistics {
    /// Total windows processed.
    pub windows_processed: u64,
    /// Windows classified as AI-generated.
    pub ai_windows: u64,
    /// Windows classified as Natural.
    pub natural_windows: u64,
    /// Windows classified as Uncertain.
    pub uncertain_windows: u64,
    /// Total alerts fired.
    pub alerts_fired: u64,
    /// Maximum consecutive AI windows seen.
    pub max_consecutive_ai: u32,
    /// Total bytes processed.
    pub total_bytes: u64,
}

/// Errors from SCAPE operations.
#[derive(Debug, Clone, PartialEq)]
pub enum ScapeError {
    /// Empty window — no data was accumulated.
    EmptyWindow,
    /// Stream already finalized.
    AlreadyFinalized,
    /// Stream is empty — nothing to finalize.
    EmptyStream,
    /// Fragment signing failed.
    SigningFailed(String),
    /// EACD analysis failed.
    DetectionFailed(String),
}

impl std::fmt::Display for ScapeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyWindow => write!(f, "Window contains no data"),
            Self::AlreadyFinalized => write!(f, "Stream already finalized"),
            Self::EmptyStream => write!(f, "Stream has no windows to finalize"),
            Self::SigningFailed(e) => write!(f, "Fragment signing failed: {}", e),
            Self::DetectionFailed(e) => write!(f, "EACD detection failed: {}", e),
        }
    }
}
