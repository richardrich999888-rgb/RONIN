//! Replay verification — Phase 2.
//!
//! Re-submits original content through the live KAIRON pipeline and compares
//! the result bit-for-bit against the stored artifact.
//!
//! This module is a stub in Phase 1; full implementation ships in Phase 2
//! once the authenticated auditor token infrastructure is in place.

use serde::{Deserialize, Serialize};

/// Request body for POST /v1/verify/replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayRequest {
    /// The original KTS v1 artifact to replay.
    pub artifact: serde_json::Value,
    /// Content bytes (base64-encoded) to re-submit.
    pub content_b64: String,
    /// MIME type of the content.
    pub content_type: String,
    /// Auditor-issued token (authenticated endpoint).
    pub auditor_token: String,
}

/// Result of a replay verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayResponse {
    /// Whether the replay produced a bit-identical result.
    pub bit_identical: bool,
    /// Whether the replay request was accepted (Phase 1: always false — not yet implemented).
    pub accepted: bool,
    /// Human-readable status.
    pub message: String,
}

/// Run a replay verification against the live pipeline.
///
/// Phase 1: returns a not-implemented response.
/// Phase 2: submits content to Gateway, compares result hash-by-hash.
pub async fn replay_verify(_request: &ReplayRequest) -> ReplayResponse {
    ReplayResponse {
        bit_identical: false,
        accepted: false,
        message: "Replay verification is not yet available (Phase 2 feature).".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_replay_returns_not_implemented() {
        let req = ReplayRequest {
            artifact: serde_json::json!({}),
            content_b64: "dGVzdA==".to_owned(),
            content_type: "text/plain".to_owned(),
            auditor_token: "tok".to_owned(),
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let resp = rt.block_on(replay_verify(&req));
        assert!(!resp.accepted);
        assert!(!resp.bit_identical);
        assert!(!resp.message.is_empty());
    }
}
