//! Content type definitions for PRISM.
//!
//! Defines the modality (Image, Video, Audio, Text) and content type
//! classifications used throughout the system.

use crate::crypto::Hash256;

/// Content modality — the fundamental type of media.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modality {
    /// Still image (photograph, screenshot, AI-generated image)
    Image,
    /// Moving video (recording, AI-generated video)
    Video,
    /// Audio content (recording, TTS, voice cloning)
    Audio,
    /// Text content (human-written, LLM-generated)
    Text,
}

/// Specific content type classification.
///
/// More granular than Modality — distinguishes origin within each modality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContentType {
    /// Camera-captured photograph
    Photograph,
    /// AI model-generated image (Stable Diffusion, DALL-E, Midjourney, etc.)
    AiGeneratedImage,
    /// Screenshot capture
    ScreenCapture,
    /// Camera-captured video recording
    VideoRecording,
    /// AI model-generated video
    AiGeneratedVideo,
    /// Microphone-captured audio recording
    AudioRecording,
    /// AI-generated audio (TTS, voice cloning)
    AiGeneratedAudio,
    /// Human-authored text
    HumanWrittenText,
    /// LLM-generated text
    AiGeneratedText,
    /// Multi-modal or transformed content
    Mixed,
    /// Origin unknown
    Unknown,
}

impl ContentType {
    /// Returns the modality for this content type.
    pub fn modality(&self) -> Modality {
        match self {
            Self::Photograph | Self::AiGeneratedImage | Self::ScreenCapture => Modality::Image,
            Self::VideoRecording | Self::AiGeneratedVideo => Modality::Video,
            Self::AudioRecording | Self::AiGeneratedAudio => Modality::Audio,
            Self::HumanWrittenText | Self::AiGeneratedText => Modality::Text,
            Self::Mixed | Self::Unknown => Modality::Image, // default fallback
        }
    }

    /// Returns true if this content type is AI-generated.
    pub fn is_ai_generated(&self) -> bool {
        matches!(
            self,
            Self::AiGeneratedImage
                | Self::AiGeneratedVideo
                | Self::AiGeneratedAudio
                | Self::AiGeneratedText
        )
    }
}

/// SHA3-256 hash of content bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ContentHash(pub Hash256);

impl ContentHash {
    /// Creates a content hash from a raw 32-byte hash.
    pub fn new(hash: Hash256) -> Self {
        Self(hash)
    }

    /// Returns the raw hash bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}
