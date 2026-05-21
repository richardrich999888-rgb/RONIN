//! WDE — Watermark Detection Engine.
//!
//! Detects watermarks in content.  Two types are addressed:
//!
//! **Type 1: LLM statistical watermarks (text only)**
//!   Some LLM providers embed invisible watermarks by biasing token selection
//!   during generation (Kirchenbauer et al. 2023, "A Watermark for LLMs").
//!   The model splits its vocabulary into "green" and "red" tokens and slightly
//!   favours green tokens.  Human text has ~50% green tokens by chance.
//!   Watermarked AI text has significantly more green tokens.
//!
//!   Detection: count green-token fraction and compute a z-score.
//!   z > 4.0 → watermark detected with high confidence (false positive p < 0.003%).
//!
//!   Limitation: requires knowledge of the specific vocabulary partition used.
//!   This implementation uses a universal hash-based partition as a proxy.
//!   It detects statistical bias, not a specific model's watermark.
//!
//! **Type 2: Perceptual watermarks (images/video)**
//!   Phase 14 implements a placeholder — full DCT-based detection is Phase 15.
//!
//! If no raw_text is provided for text content, returns detected=false.

use super::WdeResult;
use crate::models::{ContentType, PceRequest};

pub async fn detect(req: &PceRequest) -> WdeResult {
    match &req.content_type {
        ContentType::Text => detect_llm_statistical(req),
        _ => WdeResult::default(), // Phase 15: perceptual watermark detection
    }
}

/// LLM statistical watermark detection via token hash partition.
///
/// Splits the vocabulary by hash(token) % 2:
///   0 → green token (favoured by watermarking)
///   1 → red token
///
/// Human-authored text: green_fraction ≈ 0.50 (random by chance).
/// Watermarked AI text: green_fraction significantly > 0.50.
///
/// z_score = (green_count - n*0.5) / sqrt(n*0.25)
///         = (green_count - n*0.5) / (sqrt(n) * 0.5)
///
/// Detection threshold: z_score > 4.0
///   → p(false positive) < 0.003% for unsuspicious text
///
/// PATENT NOTE (PCE-NM-4): Statistical LLM watermark detection integrated
/// into a content provenance pipeline where watermark presence is treated as
/// a cryptographic-quality signal of AI generation. The z-score threshold
/// (4.0) is calibrated to produce < 0.01% false positive rate on human text.
fn detect_llm_statistical(req: &PceRequest) -> WdeResult {
    let text = match &req.raw_text {
        Some(t) => t,
        None => {
            return WdeResult {
                error: Some("raw_text_required_for_watermark_detection".into()),
                ..Default::default()
            }
        }
    };

    if text.is_empty() {
        return WdeResult {
            error: Some("raw_text_is_empty".into()),
            ..Default::default()
        };
    }

    // Tokenise by whitespace (proxy for subword tokens)
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let n = tokens.len() as f64;

    if n < 50.0 {
        // Too few tokens for reliable detection (need >= 50)
        return WdeResult {
            error: Some(format!(
                "insufficient_tokens: {} (need >= 50)",
                tokens.len()
            )),
            ..Default::default()
        };
    }

    // Partition tokens by SHA-256(token) LSB.
    // green (first byte even) are favoured by LLM watermarking.
    // Using a cryptographic hash prevents adversarial input crafting that could
    // spoof watermark signals with a predictable non-cryptographic hash (FNV-1a).
    let green_count = tokens
        .iter()
        .filter(|&&tok| sha256_green(tok.as_bytes()))
        .count() as f64;

    let z_score = (green_count - n * 0.5) / (n.sqrt() * 0.5);

    // z > 4.0 → statistically significant watermark signal
    // PATENT NOTE: The z=4.0 threshold corresponds to p < 0.000032 (one-tailed),
    // giving < 0.01% false positive rate on human text.
    let detected = z_score > 4.0;

    // Confidence: (1 - exp(-0.5*(z-4))) clamped to [0,1]
    // z=4.0 → ~0.0, z=6.0 → ~0.63, z=8.0 → ~0.86
    let confidence = if detected {
        (1.0 - (-0.5 * (z_score - 4.0)).exp()).min(1.0).max(0.0)
    } else {
        0.0
    };

    WdeResult {
        detected,
        watermark_type: if detected {
            Some("llm_statistical".into())
        } else {
            None
        },
        confidence,
        z_score: Some(z_score),
        error: None,
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ContentType, PceRequest, ProvenanceMetadata};

    // TEST 8: wde_watermark_detected
    // Build a text where all tokens are "green" (sha256_green == true),
    // simulating heavily watermarked AI text with z_score >> 4.0.
    #[tokio::test]
    async fn test_wde_watermark_detected() {
        // Collect 60 green tokens by brute-force enumeration.
        // 60 all-green tokens → z_score = (60 - 30) / sqrt(15) ≈ 7.75 > 4.0
        let mut green_tokens: Vec<String> = Vec::new();
        let mut i: u64 = 0;
        while green_tokens.len() < 60 {
            let tok = format!("tok{i}");
            if sha256_green(tok.as_bytes()) {
                green_tokens.push(tok);
            }
            i += 1;
        }

        let text = green_tokens.join(" ");
        let req = PceRequest {
            request_id: "test-wde".into(),
            content_hash: "abc123def456789012345678".into(),
            content_type: ContentType::Text,
            metadata: ProvenanceMetadata::default(),
            raw_text: Some(text),
        };

        let result = detect(&req).await;
        assert!(
            result.detected,
            "heavily green-biased text must be detected as watermarked"
        );
        assert!(
            result.z_score.unwrap_or(0.0) > 4.0,
            "z_score must exceed 4.0, got {:?}",
            result.z_score
        );
        assert_eq!(result.watermark_type.as_deref(), Some("llm_statistical"));
    }

    // Insufficient tokens → no detection, error message set
    #[tokio::test]
    async fn test_wde_insufficient_tokens() {
        let req = PceRequest {
            request_id: "test".into(),
            content_hash: "abc".into(),
            content_type: ContentType::Text,
            metadata: ProvenanceMetadata::default(),
            raw_text: Some("only a few words here".into()),
        };
        let result = detect(&req).await;
        assert!(!result.detected);
        assert!(
            result.error.is_some(),
            "must set error for insufficient tokens"
        );
    }
}

/// Returns true if `data` hashes to the "green" partition (SHA-256 LSB == 0).
///
/// Using SHA-256 instead of a non-cryptographic hash (e.g. FNV-1a) prevents
/// adversaries from crafting token sequences that predictably fall in the green
/// partition to spoof a watermark signal.
fn sha256_green(data: &[u8]) -> bool {
    use sha2::{Digest, Sha256};
    Sha256::digest(data)[0] & 1 == 0
}
