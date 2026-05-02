//! Core verification logic for KVS.
//!
//! Wraps the existing `kairon-kts-verify` library and adds:
//!   - Temporal validity check (not future-dated)
//!   - Content hash format validation (64 hex chars)
//!   - Structured 5-check output matching the KVS API spec
//!
//! All verification is deterministic and stateless.

use kairon_kts_verify::{VerificationReport, VerifyOptions};

use crate::keys::KeyStore;
use crate::types::{CheckDetail, VerifyChecks, VerifyResponse};

/// Maximum clock skew tolerance for temporal validity (5 minutes).
const MAX_FUTURE_SKEW_SECS: i64 = 300;

/// Run the full 5-check verification pipeline on a KTS v1 artifact.
///
/// Checks:
///   1. Signature validity (Ed25519 over canonical payload)
///   2. Proof hash chain (SHA-256)
///   3. Decision hash chain (SHA-256)
///   4. Temporal validity (timestamp not future-dated beyond tolerance)
///   5. Content hash format (valid 64-char hex SHA-256)
pub fn verify_artifact(
    artifact: &serde_json::Value,
    key_store: &KeyStore,
) -> VerifyResponse {
    let start = std::time::Instant::now();
    let verification_id = format!("kvs_ver_{}", uuid::Uuid::new_v4().to_string().replace('-', "")[..12].to_owned());

    // Run existing kts-verify library (checks: schema, decision_hash, proof_hash,
    // key_fingerprint, signature, audit_chain, determinism_replay)
    let options = VerifyOptions {
        chrono_base_url: None,
        check_audit_chain: false, // offline verification — no Chrono dependency
        replay: None,
        timeout_secs: 5,
    };
    let report: VerificationReport = kairon_kts_verify::verify_kts_response_value(artifact, &options);

    // Map kts-verify checks to our 5-check structure
    let signature_valid = map_check(&report, "signature", key_store);
    let proof_hash_valid = map_check(&report, "proof_hash", key_store);
    let decision_hash_valid = map_check(&report, "decision_hash", key_store);

    // Additional check 4: temporal validity
    let temporal_valid = check_temporal_validity(artifact);

    // Additional check 5: content hash format
    let content_hash_format = check_content_hash_format(artifact);

    let all_passed = signature_valid.passed
        && proof_hash_valid.passed
        && decision_hash_valid.passed
        && temporal_valid.passed
        && content_hash_format.passed;

    let elapsed_us = start.elapsed().as_micros() as u64;

    VerifyResponse {
        verified: all_passed,
        verification_id,
        checks: VerifyChecks {
            signature_valid,
            proof_hash_valid,
            decision_hash_valid,
            temporal_valid,
            content_hash_format,
        },
        verification_us: elapsed_us,
    }
}

/// Map a kts-verify CheckResult to our CheckDetail format.
fn map_check(report: &VerificationReport, check_name: &str, key_store: &KeyStore) -> CheckDetail {
    let result = report.checks.iter().find(|c| c.check == check_name);
    match result {
        Some(r) => CheckDetail {
            passed: r.valid,
            key_id: if check_name == "signature" {
                key_store.active_key_id().map(|s| s.to_owned())
            } else {
                None
            },
            detail: if r.valid { None } else { Some(r.detail.clone()) },
        },
        None => CheckDetail {
            passed: false,
            key_id: None,
            detail: Some(format!("check '{}' not executed by kts-verify", check_name)),
        },
    }
}

/// Check that the artifact's timestamp is not dated in the future.
fn check_temporal_validity(artifact: &serde_json::Value) -> CheckDetail {
    // Try to extract timestamp from KTS payload
    let timestamp_str = artifact
        .get("kts")
        .or(Some(artifact))
        .and_then(|v| v.get("audit"))
        .and_then(|a| a.get("timestamp"))
        .and_then(|t| t.as_str());

    match timestamp_str {
        Some(ts) => {
            match chrono::DateTime::parse_from_rfc3339(ts) {
                Ok(parsed) => {
                    let now = chrono::Utc::now();
                    let diff = parsed.signed_duration_since(now);
                    if diff.num_seconds() > MAX_FUTURE_SKEW_SECS {
                        CheckDetail {
                            passed: false,
                            key_id: None,
                            detail: Some(format!(
                                "timestamp is {}s in the future (max skew: {}s)",
                                diff.num_seconds(),
                                MAX_FUTURE_SKEW_SECS
                            )),
                        }
                    } else {
                        CheckDetail {
                            passed: true,
                            key_id: None,
                            detail: None,
                        }
                    }
                }
                Err(e) => CheckDetail {
                    passed: false,
                    key_id: None,
                    detail: Some(format!("invalid timestamp format: {}", e)),
                },
            }
        }
        None => CheckDetail {
            passed: false,
            key_id: None,
            detail: Some("no audit.timestamp field found".to_owned()),
        },
    }
}

/// Check that content_hash is a valid 64-character lowercase hex SHA-256 digest.
fn check_content_hash_format(artifact: &serde_json::Value) -> CheckDetail {
    let hash_str = artifact
        .get("kts")
        .or(Some(artifact))
        .and_then(|v| v.get("proof"))
        .and_then(|p| p.get("content_hash"))
        .and_then(|h| h.as_str());

    match hash_str {
        Some(h) => {
            let valid = h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit());
            CheckDetail {
                passed: valid,
                key_id: None,
                detail: if valid {
                    None
                } else {
                    Some(format!(
                        "content_hash must be 64 hex chars, got {} chars",
                        h.len()
                    ))
                },
            }
        }
        None => CheckDetail {
            passed: false,
            key_id: None,
            detail: Some("no proof.content_hash field found".to_owned()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_content_hash_valid() {
        let artifact = serde_json::json!({
            "proof": {
                "content_hash": "a".repeat(64),
            }
        });
        let result = check_content_hash_format(&artifact);
        assert!(result.passed);
    }

    #[test]
    fn test_check_content_hash_invalid_length() {
        let artifact = serde_json::json!({
            "proof": {
                "content_hash": "abc123",
            }
        });
        let result = check_content_hash_format(&artifact);
        assert!(!result.passed);
    }

    #[test]
    fn test_check_content_hash_missing() {
        let artifact = serde_json::json!({});
        let result = check_content_hash_format(&artifact);
        assert!(!result.passed);
    }

    #[test]
    fn test_temporal_validity_past_ok() {
        let ts = (chrono::Utc::now() - chrono::Duration::seconds(60)).to_rfc3339();
        let artifact = serde_json::json!({
            "audit": { "timestamp": ts }
        });
        let result = check_temporal_validity(&artifact);
        assert!(result.passed);
    }

    #[test]
    fn test_temporal_validity_future_fails() {
        let ts = (chrono::Utc::now() + chrono::Duration::seconds(600)).to_rfc3339();
        let artifact = serde_json::json!({
            "audit": { "timestamp": ts }
        });
        let result = check_temporal_validity(&artifact);
        assert!(!result.passed);
    }

    #[test]
    fn test_temporal_validity_missing() {
        let artifact = serde_json::json!({});
        let result = check_temporal_validity(&artifact);
        assert!(!result.passed);
    }
}
