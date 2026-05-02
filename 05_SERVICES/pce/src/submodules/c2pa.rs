//! C2PA Manifest Validator.
//!
//! C2PA (Coalition for Content Provenance and Authenticity) is the industry
//! standard for content provenance, backed by Adobe, Microsoft, BBC, Sony,
//! Truepic, and major camera manufacturers.
//!
//! A C2PA manifest is a JSON array of "ingredient" steps, each describing
//! who handled the content and what they did to it.  PCE validates:
//!   1. Each actor timestamp parses as ISO 8601
//!   2. Timestamps are monotonically non-decreasing
//!   3. At least one actor has action = "capture"
//!   4. Whether any actor has action = "ai_generation" (strong AI signal)
//!
//! If no manifest is provided, returns valid=None.
//! Absence of C2PA is common for older content and is penalised mildly.

use chrono::DateTime;
use serde_json::Value;

use super::C2paResult;
use crate::models::{C2paActor, PceRequest};

pub async fn validate(req: &PceRequest) -> C2paResult {
    let manifest_str = match &req.metadata.c2pa_manifest {
        Some(s) => s,
        None => {
            return C2paResult {
                valid: None,
                ai_generation_present: false,
                chain: vec![],
                error: Some("no_manifest_provided".into()),
            }
        }
    };

    let manifest_value: Value = match serde_json::from_str(manifest_str) {
        Ok(v) => v,
        Err(e) => {
            return C2paResult {
                valid: Some(false),
                ai_generation_present: false,
                chain: vec![],
                error: Some(format!("manifest parse error: {e}")),
            }
        }
    };

    // Accept both a top-level array and an object with an "ingredients" array
    let entries = match &manifest_value {
        Value::Array(arr) => arr.clone(),
        Value::Object(obj) => match obj.get("ingredients").and_then(|v| v.as_array()) {
            Some(arr) => arr.clone(),
            None => {
                return C2paResult {
                    valid: Some(false),
                    ai_generation_present: false,
                    chain: vec![],
                    error: Some(
                        "manifest must be an array or object with 'ingredients' array".into(),
                    ),
                }
            }
        },
        _ => {
            return C2paResult {
                valid: Some(false),
                ai_generation_present: false,
                chain: vec![],
                error: Some("manifest must be a JSON array".into()),
            }
        }
    };

    let mut chain: Vec<C2paActor> = Vec::new();
    let mut ai_generation_present = false;
    let mut has_capture = false;
    let mut last_ts: Option<DateTime<chrono::Utc>> = None;
    let mut monotonic_ok = true;
    let mut parse_errors: Vec<String> = Vec::new();

    for entry in &entries {
        let actor = entry
            .get("actor")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_owned();

        let action = entry
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_owned();

        if action == "ai_generation" {
            ai_generation_present = true;
        }
        if action == "capture" {
            has_capture = true;
        }

        // Parse and validate timestamp
        let timestamp_str = entry.get("timestamp").and_then(|v| v.as_str());
        let (ts_opt, sig_valid) = if let Some(ts_raw) = timestamp_str {
            match DateTime::parse_from_rfc3339(ts_raw) {
                Ok(parsed) => {
                    let utc = parsed.with_timezone(&chrono::Utc);
                    // Check monotonicity
                    if let Some(prev) = last_ts {
                        if utc < prev {
                            monotonic_ok = false;
                        }
                    }
                    last_ts = Some(utc);
                    (Some(ts_raw.to_owned()), true)
                }
                Err(e) => {
                    parse_errors.push(format!("timestamp parse error in actor '{actor}': {e}"));
                    (Some(ts_raw.to_owned()), false)
                }
            }
        } else {
            (None, true) // No timestamp is allowed; not a validity failure
        };

        // Actor-level signature valid field (optional in manifest)
        let actor_sig_valid = entry
            .get("signature_valid")
            .and_then(|v| v.as_bool())
            .unwrap_or(sig_valid);

        chain.push(C2paActor {
            actor,
            action,
            timestamp: ts_opt,
            signature_valid: actor_sig_valid,
        });
    }

    // Validity conditions:
    //   - Parsed without errors
    //   - Has at least one "capture" actor
    //   - Timestamps are monotonically non-decreasing
    let valid = parse_errors.is_empty() && has_capture && monotonic_ok;

    let error = if !parse_errors.is_empty() {
        Some(parse_errors.join("; "))
    } else if !has_capture {
        Some("no_capture_actor".into())
    } else if !monotonic_ok {
        Some("non_monotonic_timestamps".into())
    } else {
        None
    };

    C2paResult {
        valid: Some(valid),
        ai_generation_present,
        chain,
        error,
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ContentType, PceRequest, ProvenanceMetadata};
    use serde_json::json;

    fn req_with_manifest(manifest: serde_json::Value) -> PceRequest {
        PceRequest {
            request_id: "test".into(),
            content_hash: "abc".into(),
            content_type: ContentType::Image,
            metadata: ProvenanceMetadata {
                c2pa_manifest: Some(manifest.to_string()),
                ..Default::default()
            },
            raw_text: None,
        }
    }

    // TEST 3: valid chain (capture → edit → publish, ascending timestamps)
    #[tokio::test]
    async fn test_c2pa_valid_chain() {
        let manifest = json!([
            {"actor": "Nikon Z9", "action": "capture",
             "timestamp": "2024-03-21T09:14:00Z", "signature_valid": true},
            {"actor": "Adobe Lightroom", "action": "edit",
             "timestamp": "2024-03-21T11:30:00Z", "signature_valid": true},
            {"actor": "Reuters CMS", "action": "publish",
             "timestamp": "2024-03-21T14:00:00Z", "signature_valid": true}
        ]);
        let result = validate(&req_with_manifest(manifest)).await;
        assert_eq!(result.valid, Some(true), "valid chain must be accepted");
        assert!(!result.ai_generation_present);
        assert_eq!(result.chain.len(), 3);
    }

    // TEST 4: manifest with ai_generation action must set flag
    #[tokio::test]
    async fn test_c2pa_detects_ai_generation() {
        let manifest = json!([
            {"actor": "StableDiffusion", "action": "ai_generation",
             "timestamp": "2024-03-21T09:00:00Z", "signature_valid": true},
            {"actor": "Editor", "action": "edit",
             "timestamp": "2024-03-21T10:00:00Z", "signature_valid": true}
        ]);
        let result = validate(&req_with_manifest(manifest)).await;
        assert!(
            result.ai_generation_present,
            "ai_generation action must set flag"
        );
        // Chain has no "capture" actor → valid = false, but flag is still set
        assert!(!result.valid.unwrap_or(true));
    }

    #[tokio::test]
    async fn test_c2pa_absent_returns_none() {
        let req = PceRequest {
            request_id: "test".into(),
            content_hash: "abc".into(),
            content_type: ContentType::Image,
            metadata: ProvenanceMetadata::default(),
            raw_text: None,
        };
        let result = validate(&req).await;
        assert_eq!(result.valid, None);
    }

    #[tokio::test]
    async fn test_c2pa_non_monotonic_timestamps_invalid() {
        let manifest = json!([
            {"actor": "Camera", "action": "capture",
             "timestamp": "2024-03-21T12:00:00Z"},
            {"actor": "Editor", "action": "edit",
             "timestamp": "2024-03-21T10:00:00Z"}  // before capture
        ]);
        let result = validate(&req_with_manifest(manifest)).await;
        assert_eq!(result.valid, Some(false));
        assert!(result.error.as_deref().unwrap_or("").contains("monotonic"));
    }
}
