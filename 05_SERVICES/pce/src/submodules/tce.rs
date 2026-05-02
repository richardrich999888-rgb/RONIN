//! TCE — Temporal Consistency Engine.
//!
//! Validates that all timestamps associated with the content are internally
//! consistent and physically plausible.
//!
//! Checks performed (when sufficient data is present):
//!   1. claimed_timestamp vs exif_timestamp: must be within 48 hours.
//!   2. C2PA chain timestamps: must be monotonically non-decreasing.
//!   3. Edit-before-capture: no "edit" action timestamp < "capture" timestamp.
//!
//! The most powerful check is #3: it is physically impossible to edit a file
//! before it was captured.  Any such anomaly is strong evidence of fabrication.
//!
//! Returns consistent=None when insufficient timestamp data is available.
//! This is common for screenshots and recaptured content — treated as neutral.

use chrono::DateTime;

use super::TceResult;
use crate::models::PceRequest;

pub async fn check(req: &PceRequest) -> TceResult {
    let mut anomalies: Vec<String> = Vec::new();
    let mut checks_run = 0usize;

    // ── Check 1: claimed vs EXIF timestamp ────────────────────────────────────
    if let (Some(claimed_str), Some(exif_str)) = (
        &req.metadata.claimed_timestamp,
        &req.metadata.exif_timestamp,
    ) {
        checks_run += 1;

        let claimed = parse_timestamp(claimed_str);
        let exif = parse_timestamp(exif_str);

        match (claimed, exif) {
            (Some(c), Some(e)) => {
                let diff_hours = (c - e).abs().num_hours();
                if diff_hours > 48 {
                    anomalies.push(format!(
                        "timestamp_mismatch: claimed ({claimed_str}) and EXIF ({exif_str}) differ by {diff_hours}h"
                    ));
                }
            }
            _ => {
                anomalies.push(
                    "timestamp_parse_error: could not parse claimed or EXIF timestamp".into(),
                );
            }
        }
    }

    // ── Check 2 & 3: C2PA chain consistency ───────────────────────────────────
    // Parse the C2PA manifest from metadata (same source as c2pa.rs)
    if let Some(manifest_str) = &req.metadata.c2pa_manifest {
        match serde_json::from_str::<serde_json::Value>(manifest_str) {
            Err(_) => {
                // Malformed manifest JSON — record as an anomaly and count the check.
                // Silent bypass would allow attackers to evade temporal validation by
                // submitting invalid JSON in c2pa_manifest.
                anomalies.push(
                    "c2pa_manifest_parse_error: c2pa_manifest field contains invalid JSON".into(),
                );
                checks_run += 1;
            }
            Ok(entries) => {
            let arr = match &entries {
                serde_json::Value::Array(a) => Some(a.clone()),
                serde_json::Value::Object(o) => {
                    o.get("ingredients").and_then(|v| v.as_array()).cloned()
                }
                _ => None,
            };

            if let Some(arr) = arr {
                checks_run += 1;

                // Extract (action, timestamp) pairs that have parseable timestamps
                let timestamped: Vec<(String, DateTime<chrono::Utc>)> = arr
                    .iter()
                    .filter_map(|entry| {
                        let action = entry.get("action")?.as_str()?.to_owned();
                        let ts_str = entry.get("timestamp")?.as_str()?;
                        parse_timestamp(ts_str).map(|ts| (action, ts))
                    })
                    .collect();

                // Check 2: monotonicity
                for window in timestamped.windows(2) {
                    if window[1].1 < window[0].1 {
                        anomalies.push(format!(
                            "non_monotonic_chain: '{}' at {} is before '{}' at {}",
                            window[1].0,
                            window[1].1.format("%Y-%m-%dT%H:%M:%SZ"),
                            window[0].0,
                            window[0].1.format("%Y-%m-%dT%H:%M:%SZ"),
                        ));
                    }
                }

                // Check 3: edit-before-capture impossibility
                let capture_ts = timestamped
                    .iter()
                    .find(|(action, _)| action == "capture")
                    .map(|(_, ts)| *ts);

                if let Some(capture_time) = capture_ts {
                    for (action, ts) in &timestamped {
                        if action != "capture" && *ts < capture_time {
                            anomalies.push(format!(
                                "edit_before_capture: action '{}' at {} precedes capture at {}",
                                action,
                                ts.format("%Y-%m-%dT%H:%M:%SZ"),
                                capture_time.format("%Y-%m-%dT%H:%M:%SZ"),
                            ));
                        }
                    }
                }
            }
            } // Ok(entries) arm
        } // match
    }

    if checks_run == 0 {
        // Insufficient data — cannot make a consistency determination
        return TceResult {
            consistent: None,
            anomalies,
            error: Some("no_timestamps_available".into()),
        };
    }

    TceResult {
        consistent: Some(anomalies.is_empty()),
        anomalies,
        error: None,
    }
}

/// Parse an ISO 8601 / RFC 3339 timestamp string.
fn parse_timestamp(s: &str) -> Option<DateTime<chrono::Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&chrono::Utc))
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ContentType, PceRequest, ProvenanceMetadata};
    use serde_json::json;

    fn req_with_timestamps(
        claimed: Option<&str>,
        exif: Option<&str>,
        manifest: Option<serde_json::Value>,
    ) -> PceRequest {
        PceRequest {
            request_id: "test".into(),
            content_hash: "abc".into(),
            content_type: ContentType::Video,
            metadata: ProvenanceMetadata {
                claimed_timestamp: claimed.map(String::from),
                exif_timestamp: exif.map(String::from),
                c2pa_manifest: manifest.map(|v| v.to_string()),
                ..Default::default()
            },
            raw_text: None,
        }
    }

    // TEST 5: edit timestamp before capture timestamp is physically impossible
    #[tokio::test]
    async fn test_tce_detects_impossible_edit() {
        let manifest = json!([
            {"actor": "Camera",  "action": "capture",
             "timestamp": "2024-03-21T12:00:00Z"},
            {"actor": "Editor",  "action": "edit",
             "timestamp": "2024-03-20T10:00:00Z"},  // DAY BEFORE capture!
            {"actor": "CMS",     "action": "publish",
             "timestamp": "2024-03-21T14:00:00Z"}
        ]);

        let req = req_with_timestamps(
            Some("2024-03-21T12:00:00Z"),
            Some("2024-03-21T12:00:00Z"),
            Some(manifest),
        );
        let result = check(&req).await;

        assert_eq!(
            result.consistent,
            Some(false),
            "edit before capture must mark temporal_consistent = false"
        );
        assert!(
            result
                .anomalies
                .iter()
                .any(|a| a.contains("edit_before_capture")),
            "anomalies must contain 'edit_before_capture', got: {:?}",
            result.anomalies
        );
    }

    #[tokio::test]
    async fn test_tce_valid_timestamps() {
        let manifest = json!([
            {"actor": "Camera", "action": "capture", "timestamp": "2024-03-21T09:00:00Z"},
            {"actor": "Editor", "action": "edit",    "timestamp": "2024-03-21T11:00:00Z"},
            {"actor": "CMS",    "action": "publish", "timestamp": "2024-03-21T14:00:00Z"}
        ]);

        let req = req_with_timestamps(
            Some("2024-03-21T09:00:00Z"),
            Some("2024-03-21T09:05:00Z"),
            Some(manifest),
        );
        let result = check(&req).await;

        assert_eq!(result.consistent, Some(true));
        assert!(result.anomalies.is_empty());
    }

    #[tokio::test]
    async fn test_tce_no_data_returns_none() {
        let req = req_with_timestamps(None, None, None);
        let result = check(&req).await;
        assert_eq!(
            result.consistent, None,
            "no timestamp data must return None"
        );
    }

    #[tokio::test]
    async fn test_tce_claimed_exif_mismatch() {
        // 72 hours apart — exceeds 48h tolerance
        let req = req_with_timestamps(
            Some("2024-03-24T00:00:00Z"),
            Some("2024-03-21T00:00:00Z"),
            None,
        );
        let result = check(&req).await;
        assert_eq!(result.consistent, Some(false));
        assert!(result
            .anomalies
            .iter()
            .any(|a| a.contains("timestamp_mismatch")));
    }
}
