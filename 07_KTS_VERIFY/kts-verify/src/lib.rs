use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use kairon_contracts::{
    KtsAudit, KtsDecision, KtsExplainability, KtsIdentity, KtsProvenance, KtsResponseV1,
    KtsTriStateVerdict,
};
use reqwest::blocking::multipart;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayOptions {
    pub gateway_url: String,
    pub api_key: String,
    pub agent_token: String,
    pub content_bytes: Vec<u8>,
    pub content_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chrono_base_url: Option<String>,
    pub check_audit_chain: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay: Option<ReplayOptions>,
    pub timeout_secs: u64,
}

impl Default for VerifyOptions {
    fn default() -> Self {
        Self {
            chrono_base_url: None,
            check_audit_chain: true,
            replay: None,
            timeout_secs: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub check: String,
    pub valid: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub valid: bool,
    pub checks: Vec<CheckResult>,
}

fn sha256_hex_bytes(v: &[u8]) -> String {
    hex::encode(Sha256::digest(v))
}

fn sha256_hex_str(v: &str) -> String {
    sha256_hex_bytes(v.as_bytes())
}

fn verdict_token(v: &KtsTriStateVerdict) -> &'static str {
    match v {
        KtsTriStateVerdict::Ai => "AI",
        KtsTriStateVerdict::Human => "HUMAN",
        KtsTriStateVerdict::Uncertain => "UNCERTAIN",
    }
}

fn compute_decision_hash(
    decision: &KtsDecision,
    explainability: &KtsExplainability,
    provenance: &KtsProvenance,
    identity: &KtsIdentity,
) -> String {
    let basis = explainability.decision_basis.join("||");
    let delegation = identity.delegation_chain.join("->");
    let signals = &explainability.signals;
    let canonical = format!(
        "{:.6}|{}|{:.6}|{}|{}|{}|{}|{}|{}|{:.6}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        decision.trust_score,
        verdict_token(&decision.verdict),
        decision.confidence,
        decision.risk_level,
        basis,
        explainability.evidence_block.provenance,
        explainability.evidence_block.entropy,
        explainability.evidence_block.statistical,
        explainability.evidence_block.consensus,
        signals.prism_score,
        signals
            .neca_score
            .map(|v| format!("{:.6}", v))
            .unwrap_or_else(|| "NA".to_owned()),
        signals
            .provenance_score
            .map(|v| format!("{:.6}", v))
            .unwrap_or_else(|| "NA".to_owned()),
        provenance.source_type,
        format!("{:.6}", provenance.metadata_score),
        if provenance.flags.c2pa { "1" } else { "0" },
        if provenance.flags.signature { "1" } else { "0" },
        if provenance.flags.timestamp { "1" } else { "0" },
        identity.issuer,
        format!("{}|{}", identity.token_fingerprint, delegation),
    );
    sha256_hex_str(&canonical)
}

fn compute_proof_hash(content_hash: &str, decision_hash: &str, audit: &KtsAudit) -> String {
    let canonical = format!(
        "{}|{}|{}|{}|{}|{}",
        content_hash,
        decision_hash,
        audit.trace_id,
        audit.timestamp,
        audit.chain_position,
        audit.entry_hash
    );
    sha256_hex_str(&canonical)
}

fn signature_payload(
    version: &str,
    content_hash: &str,
    decision_hash: &str,
    proof_hash: &str,
    trace_id: &str,
    chain_position: u64,
) -> String {
    format!(
        "KTSv1|{}|{}|{}|{}|{}|{}",
        version, content_hash, decision_hash, proof_hash, trace_id, chain_position
    )
}

fn extract_kts(value: &serde_json::Value) -> Result<KtsResponseV1, String> {
    if let Some(v) = value.get("kts") {
        serde_json::from_value(v.clone()).map_err(|e| format!("invalid embedded kts payload: {e}"))
    } else {
        serde_json::from_value(value.clone()).map_err(|e| format!("invalid kts payload: {e}"))
    }
}

fn infer_chrono_base(options: &VerifyOptions, kts: &KtsResponseV1) -> Option<String> {
    if let Some(v) = &options.chrono_base_url {
        return Some(v.trim_end_matches('/').to_owned());
    }
    if let Some(audit_ref) = &kts.audit.audit_log_ref {
        if let Some(idx) = audit_ref.find("/v1/trace/") {
            return Some(audit_ref[..idx].trim_end_matches('/').to_owned());
        }
    }
    None
}

fn verify_signature(kts: &KtsResponseV1) -> Result<(), String> {
    let pk_bytes = STANDARD
        .decode(&kts.proof.public_key)
        .map_err(|e| format!("invalid proof.public_key base64: {e}"))?;
    let pk_arr: [u8; 32] = pk_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "proof.public_key must decode to 32 bytes".to_owned())?;
    let vk = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| format!("invalid Ed25519 public key: {e}"))?;

    let sig_bytes = STANDARD
        .decode(&kts.proof.signature)
        .map_err(|e| format!("invalid proof.signature base64: {e}"))?;
    let sig_arr: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "proof.signature must decode to 64 bytes".to_owned())?;
    let sig = Signature::from_bytes(&sig_arr);

    let payload = signature_payload(
        &kts.version,
        &kts.proof.content_hash,
        &kts.proof.decision_hash,
        &kts.proof.proof_hash,
        &kts.audit.trace_id,
        kts.audit.chain_position,
    );

    vk.verify(payload.as_bytes(), &sig)
        .map_err(|e| format!("signature verification failed: {e}"))
}

fn verify_audit_chain(
    kts: &KtsResponseV1,
    chrono_base: &str,
    timeout: Duration,
) -> Result<(), String> {
    let c = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))?;

    let verify_url = format!("{}/v1/trace/{}/verify", chrono_base, kts.audit.trace_id);
    let verify_resp: serde_json::Value = c
        .get(&verify_url)
        .send()
        .map_err(|e| format!("chrono verify request failed: {e}"))?
        .json()
        .map_err(|e| format!("chrono verify JSON parse failed: {e}"))?;
    let valid = verify_resp
        .get("valid")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !valid {
        return Err(format!("chrono chain invalid: {}", verify_resp));
    }

    let trace_url = format!("{}/v1/trace/{}", chrono_base, kts.audit.trace_id);
    let trace_resp: serde_json::Value = c
        .get(&trace_url)
        .send()
        .map_err(|e| format!("chrono trace request failed: {e}"))?
        .json()
        .map_err(|e| format!("chrono trace JSON parse failed: {e}"))?;

    let entries = trace_resp
        .get("entries")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "chrono trace response missing entries[]".to_owned())?;

    let maybe_entry = entries.iter().find(|e| {
        e.get("sequence")
            .and_then(|s| s.as_u64())
            .map(|s| s == kts.audit.chain_position)
            .unwrap_or(false)
    });
    let entry = maybe_entry.ok_or_else(|| {
        format!(
            "chain_position {} not found in chrono trace",
            kts.audit.chain_position
        )
    })?;
    let entry_hash = entry
        .get("entry_hash")
        .and_then(|h| h.as_str())
        .ok_or_else(|| "chrono entry missing entry_hash".to_owned())?;
    if entry_hash != kts.audit.entry_hash {
        return Err(format!(
            "audit entry_hash mismatch: response={} chrono={}",
            kts.audit.entry_hash, entry_hash
        ));
    }
    Ok(())
}

fn verify_replay(
    kts: &KtsResponseV1,
    replay: &ReplayOptions,
    timeout: Duration,
) -> Result<(), String> {
    let c = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| format!("failed to build replay client: {e}"))?;
    let url = format!(
        "{}/v1/trust/evaluate",
        replay.gateway_url.trim_end_matches('/')
    );

    let part = multipart::Part::bytes(replay.content_bytes.clone())
        .file_name("content.bin")
        .mime_str("application/octet-stream")
        .map_err(|e| format!("replay multipart mime error: {e}"))?;
    let form = multipart::Form::new()
        .part("content", part)
        .text("content_type", replay.content_type.clone())
        .text("agent_token", replay.agent_token.clone())
        .text("kts_mode", "true");

    let value: serde_json::Value = c
        .post(&url)
        .header("x-api-key", replay.api_key.clone())
        .multipart(form)
        .send()
        .map_err(|e| format!("replay request failed: {e}"))?
        .json()
        .map_err(|e| format!("replay JSON parse failed: {e}"))?;

    let replay_kts = extract_kts(&value)?;
    if replay_kts.proof.decision_hash != kts.proof.decision_hash {
        return Err(format!(
            "replay decision_hash mismatch: expected={} got={}",
            kts.proof.decision_hash, replay_kts.proof.decision_hash
        ));
    }
    Ok(())
}

pub fn verify_kts_response_value(
    value: &serde_json::Value,
    options: &VerifyOptions,
) -> VerificationReport {
    let mut checks = Vec::new();
    let timeout = Duration::from_secs(options.timeout_secs.max(1));

    let kts = match extract_kts(value) {
        Ok(v) => v,
        Err(e) => {
            checks.push(CheckResult {
                check: "schema".to_owned(),
                valid: false,
                detail: e,
            });
            return VerificationReport {
                valid: false,
                checks,
            };
        }
    };
    checks.push(CheckResult {
        check: "schema".to_owned(),
        valid: true,
        detail: "KTS payload parsed".to_owned(),
    });

    let computed_decision_hash = compute_decision_hash(
        &kts.decision,
        &kts.explainability,
        &kts.provenance,
        &kts.identity,
    );
    let decision_ok = computed_decision_hash == kts.proof.decision_hash;
    checks.push(CheckResult {
        check: "decision_hash".to_owned(),
        valid: decision_ok,
        detail: if decision_ok {
            "decision hash matches".to_owned()
        } else {
            format!(
                "decision hash mismatch: expected={} got={}",
                computed_decision_hash, kts.proof.decision_hash
            )
        },
    });

    let computed_proof_hash = compute_proof_hash(
        &kts.proof.content_hash,
        &kts.proof.decision_hash,
        &kts.audit,
    );
    let proof_ok = computed_proof_hash == kts.proof.proof_hash;
    checks.push(CheckResult {
        check: "proof_hash".to_owned(),
        valid: proof_ok,
        detail: if proof_ok {
            "proof hash matches".to_owned()
        } else {
            format!(
                "proof hash mismatch: expected={} got={}",
                computed_proof_hash, kts.proof.proof_hash
            )
        },
    });

    let fp = sha256_hex_bytes(
        &STANDARD
            .decode(&kts.proof.public_key)
            .unwrap_or_else(|_| Vec::new()),
    );
    checks.push(CheckResult {
        check: "key_fingerprint".to_owned(),
        valid: fp == kts.proof.key_fingerprint,
        detail: if fp == kts.proof.key_fingerprint {
            "public key fingerprint matches".to_owned()
        } else {
            format!(
                "key fingerprint mismatch: expected={} got={}",
                fp, kts.proof.key_fingerprint
            )
        },
    });

    match verify_signature(&kts) {
        Ok(_) => checks.push(CheckResult {
            check: "signature".to_owned(),
            valid: true,
            detail: "Ed25519 signature valid".to_owned(),
        }),
        Err(e) => checks.push(CheckResult {
            check: "signature".to_owned(),
            valid: false,
            detail: e,
        }),
    }

    if options.check_audit_chain {
        match infer_chrono_base(options, &kts) {
            Some(base) => match verify_audit_chain(&kts, &base, timeout) {
                Ok(_) => checks.push(CheckResult {
                    check: "audit_chain".to_owned(),
                    valid: true,
                    detail: "Chrono chain verified and audit linkage matches".to_owned(),
                }),
                Err(e) => checks.push(CheckResult {
                    check: "audit_chain".to_owned(),
                    valid: false,
                    detail: e,
                }),
            },
            None => checks.push(CheckResult {
                check: "audit_chain".to_owned(),
                valid: false,
                detail: "chrono_base_url not provided and not inferable from audit_log_ref"
                    .to_owned(),
            }),
        }
    }

    if let Some(replay) = &options.replay {
        match verify_replay(&kts, replay, timeout) {
            Ok(_) => checks.push(CheckResult {
                check: "determinism_replay".to_owned(),
                valid: true,
                detail: "replay decision hash matches".to_owned(),
            }),
            Err(e) => checks.push(CheckResult {
                check: "determinism_replay".to_owned(),
                valid: false,
                detail: e,
            }),
        }
    } else {
        checks.push(CheckResult {
            check: "determinism_replay".to_owned(),
            valid: true,
            detail: "replay skipped (optional)".to_owned(),
        });
    }

    let valid = checks.iter().all(|c| c.valid);
    VerificationReport { valid, checks }
}
