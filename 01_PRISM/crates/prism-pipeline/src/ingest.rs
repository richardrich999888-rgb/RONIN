//! Phase 1 — Content Ingestion.
//!
//! Normalizes content from files, raw bytes, or text into a common
//! `NormalizedContent` struct with cryptographic hash and metadata.

use prism_core::ports::Hasher;
use prism_crypto::PrismCrypto;
use prism_types::content::{ContentType, Modality};
use prism_types::crypto::Hash256;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Normalized content ready for the PRISM pipeline.
#[derive(Clone, Debug)]
pub struct NormalizedContent {
    /// Raw content bytes
    pub content_bytes: Vec<u8>,
    /// SHA3-256 hash of content
    pub content_hash: Hash256,
    /// Detected content type
    pub content_type: ContentType,
    /// Content modality
    pub modality: Modality,
    /// Size in bytes
    pub size: usize,
    /// Ingestion timestamp (millis since epoch)
    pub timestamp: u64,
    /// Source filename (if from file)
    pub source: Option<String>,
}

/// Errors during content ingestion.
#[derive(Clone, Debug, PartialEq)]
pub enum IngestError {
    EmptyContent,
    FileReadError(String),
    UnsupportedFormat(String),
}

impl std::fmt::Display for IngestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IngestError::EmptyContent => write!(f, "Content is empty"),
            IngestError::FileReadError(e) => write!(f, "File read error: {}", e),
            IngestError::UnsupportedFormat(e) => write!(f, "Unsupported format: {}", e),
        }
    }
}

/// Ingest a file from disk.
///
/// Reads file bytes, detects content type from extension, computes SHA3-256 hash.
pub fn ingest_file(path: &Path) -> Result<NormalizedContent, IngestError> {
    let bytes = std::fs::read(path).map_err(|e| IngestError::FileReadError(e.to_string()))?;

    if bytes.is_empty() {
        return Err(IngestError::EmptyContent);
    }

    let content_type = detect_content_type_from_extension(path);
    let filename = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string());

    build_normalized(bytes, content_type, filename)
}

/// Ingest raw bytes with an explicit content type.
pub fn ingest_bytes(
    bytes: Vec<u8>,
    content_type: ContentType,
) -> Result<NormalizedContent, IngestError> {
    if bytes.is_empty() {
        return Err(IngestError::EmptyContent);
    }
    build_normalized(bytes, content_type, None)
}

/// Ingest text content as UTF-8 bytes.
pub fn ingest_text(text: &str) -> Result<NormalizedContent, IngestError> {
    if text.is_empty() {
        return Err(IngestError::EmptyContent);
    }
    let bytes = text.as_bytes().to_vec();
    build_normalized(bytes, ContentType::HumanWrittenText, None)
}

/// Build a NormalizedContent from raw bytes.
fn build_normalized(
    bytes: Vec<u8>,
    content_type: ContentType,
    source: Option<String>,
) -> Result<NormalizedContent, IngestError> {
    let crypto = PrismCrypto::new();
    let content_hash = crypto.hash(&bytes);
    let size = bytes.len();
    let modality = content_type.modality();
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    Ok(NormalizedContent {
        content_bytes: bytes,
        content_hash,
        content_type,
        modality,
        size,
        timestamp,
        source,
    })
}

/// Detect content type from file extension.
fn detect_content_type_from_extension(path: &Path) -> ContentType {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        // Image formats
        "png" | "jpg" | "jpeg" | "bmp" | "tiff" | "tif" | "webp" | "heic" | "heif" => {
            ContentType::Photograph
        }
        // Video formats
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "flv" => ContentType::VideoRecording,
        // Audio formats
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => ContentType::AudioRecording,
        // Text formats
        "txt" | "md" | "json" | "xml" | "csv" | "html" | "htm" | "yaml" | "yml" | "toml"
        | "rs" | "py" | "js" | "ts" | "go" | "c" | "cpp" | "h" | "java" | "rb" | "sh"
        | "bat" | "ps1" | "css" | "scss" | "less" | "sql" | "log" | "cfg" | "ini"
        | "conf" | "env" | "dockerfile" => ContentType::HumanWrittenText,
        // PDF and documents treated as binary/mixed
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" => ContentType::Mixed,
        // Default: unknown binary
        _ => ContentType::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_ingest_text() {
        let content = ingest_text("Hello, PRISM!").unwrap();
        assert_eq!(content.size, 13);
        assert_eq!(content.content_type, ContentType::HumanWrittenText);
        assert_eq!(content.modality, Modality::Text);
        assert_ne!(content.content_hash, [0u8; 32]);
    }

    #[test]
    fn test_ingest_text_empty_fails() {
        let result = ingest_text("");
        assert_eq!(result.err(), Some(IngestError::EmptyContent));
    }

    #[test]
    fn test_ingest_bytes() {
        let data = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let content = ingest_bytes(data.clone(), ContentType::Photograph).unwrap();
        assert_eq!(content.size, 4);
        assert_eq!(content.content_type, ContentType::Photograph);
        assert_eq!(content.modality, Modality::Image);
    }

    #[test]
    fn test_ingest_bytes_empty_fails() {
        let result = ingest_bytes(vec![], ContentType::Photograph);
        assert_eq!(result.err(), Some(IngestError::EmptyContent));
    }

    #[test]
    fn test_ingest_file() {
        let dir = std::env::temp_dir().join("prism_test_ingest");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.txt");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"test file content").unwrap();
        drop(f);

        let content = ingest_file(&path).unwrap();
        assert_eq!(content.size, 17);
        assert_eq!(content.content_type, ContentType::HumanWrittenText);
        assert!(content.source.is_some());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn test_hash_deterministic() {
        let c1 = ingest_text("same content").unwrap();
        let c2 = ingest_text("same content").unwrap();
        assert_eq!(c1.content_hash, c2.content_hash);
    }

    #[test]
    fn test_hash_differs_for_different_content() {
        let c1 = ingest_text("content A").unwrap();
        let c2 = ingest_text("content B").unwrap();
        assert_ne!(c1.content_hash, c2.content_hash);
    }

    #[test]
    fn test_extension_detection() {
        assert_eq!(
            detect_content_type_from_extension(Path::new("photo.jpg")),
            ContentType::Photograph
        );
        assert_eq!(
            detect_content_type_from_extension(Path::new("video.mp4")),
            ContentType::VideoRecording
        );
        assert_eq!(
            detect_content_type_from_extension(Path::new("song.mp3")),
            ContentType::AudioRecording
        );
        assert_eq!(
            detect_content_type_from_extension(Path::new("code.rs")),
            ContentType::HumanWrittenText
        );
        assert_eq!(
            detect_content_type_from_extension(Path::new("data.bin")),
            ContentType::Unknown
        );
    }
}
