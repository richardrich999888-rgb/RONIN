//! Axum route handlers for all Chrono endpoints.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use crate::{
    chain,
    models::{
        AppendRequest, AppendResponse, BeginRequest, BeginResponse, ErrorBody, ExportPayload,
        ExportResponse, HashLookupResponse, HealthResponse, PublicKeyResponse, TraceEntry,
        TraceResponse, VerifyResponse,
    },
    store::{self, LogEntry, TraceHead},
    AppState,
};

type ApiError = (StatusCode, Json<ErrorBody>);

fn bad_request(msg: impl Into<String>) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorBody { error: msg.into() }),
    )
}

fn not_found(msg: impl Into<String>) -> ApiError {
    (StatusCode::NOT_FOUND, Json(ErrorBody { error: msg.into() }))
}

fn internal(msg: impl Into<String>) -> ApiError {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorBody { error: msg.into() }),
    )
}

// ── GET /health ───────────────────────────────────────────────────────────────

pub async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "chrono",
        version: env!("CARGO_PKG_VERSION"),
        chain_algorithm: "SHA3-256",
        signing_algorithm: "Ed25519",
        key_fingerprint: state.signing_key.fingerprint.clone(),
    })
}

// ── GET /v1/trace/public-key ──────────────────────────────────────────────────

pub async fn public_key(State(state): State<Arc<AppState>>) -> Json<PublicKeyResponse> {
    Json(PublicKeyResponse {
        public_key_pem: state.signing_key.public_pem.clone(),
        key_fingerprint: state.signing_key.fingerprint.clone(),
        algorithm: "Ed25519",
    })
}

// ── POST /v1/trace/begin ─────────────────────────────────────────────────────

pub async fn begin_trace(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BeginRequest>,
) -> Result<Json<BeginResponse>, ApiError> {
    if uuid::Uuid::parse_str(&req.trace_id).is_err() {
        return Err(bad_request("trace_id must be a valid UUID"));
    }

    let mut traces = state.traces.lock().await;

    if traces.contains_key(&req.trace_id) {
        return Err(bad_request(format!(
            "trace {} already exists",
            req.trace_id
        )));
    }

    // If a JSONL file already exists on disk (from a prior run), reject to avoid
    // confusion — the caller should use /v1/trace/{id} to read existing traces.
    if store::trace_exists(&state.log_dir, &req.trace_id) {
        return Err(bad_request(format!(
            "trace {} already exists on disk — use GET /v1/trace/{} to read it",
            req.trace_id, req.trace_id
        )));
    }

    let started_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    // Write the trace_begin entry to disk so hash_lookup can find it by content_hash.
    let metadata_val = req.metadata.clone().unwrap_or(serde_json::json!({}));
    let data_json = serde_json::to_string(&metadata_val)
        .map_err(|e| internal(format!("failed to serialise metadata: {e}")))?;
    let entry_hash = chain::compute_entry_hash(1, "trace_begin", &data_json, chain::GENESIS, None);
    let begin_entry = LogEntry {
        trace_id: req.trace_id.clone(),
        sequence: 1,
        event: "trace_begin".to_owned(),
        data: metadata_val,
        data_json,
        previous_hash: chain::GENESIS.to_owned(),
        entry_hash: entry_hash.clone(),
        appended_at: started_at.clone(),
        delegation_binding: None,
    };
    store::append_to_disk(&state.log_dir, &begin_entry)
        .map_err(|e| internal(format!("disk write failed: {e}")))?;

    traces.insert(
        req.trace_id.clone(),
        TraceHead {
            sequence: 1,
            last_hash: entry_hash,
        },
    );

    tracing::info!(
        trace_id = %req.trace_id,
        metadata = ?req.metadata,
        "trace begun"
    );

    Ok(Json(BeginResponse {
        trace_id: req.trace_id,
        started_at,
    }))
}

// ── POST /v1/trace/append ─────────────────────────────────────────────────────

pub async fn append_entry(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AppendRequest>,
) -> Result<Json<AppendResponse>, ApiError> {
    if uuid::Uuid::parse_str(&req.trace_id).is_err() {
        return Err(bad_request("trace_id must be a valid UUID"));
    }
    if req.event.is_empty() {
        return Err(bad_request("event must not be empty"));
    }

    let mut traces = state.traces.lock().await;

    let head = traces.get_mut(&req.trace_id).ok_or_else(|| {
        not_found(format!(
            "trace {} not found — call begin first",
            req.trace_id
        ))
    })?;

    let sequence = head
        .sequence
        .checked_add(1)
        .ok_or_else(|| internal("sequence counter overflow"))?;
    let appended_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    // Canonical compact JSON string — stored in data_json for stable hash verification.
    let data_json = serde_json::to_string(&req.data)
        .map_err(|e| internal(format!("failed to serialise data: {e}")))?;

    // NM-A4: if delegation_binding is present, serialise it and include in hash.
    let binding_json = req
        .delegation_binding
        .as_ref()
        .and_then(|b| serde_json::to_string(b).ok());

    let entry_hash = chain::compute_entry_hash(
        sequence,
        &req.event,
        &data_json,
        &head.last_hash,
        binding_json.as_deref(),
    );

    let entry = LogEntry {
        trace_id: req.trace_id.clone(),
        sequence,
        event: req.event.clone(),
        data: req.data,
        data_json,
        previous_hash: head.last_hash.clone(),
        entry_hash: entry_hash.clone(),
        appended_at: appended_at.clone(),
        delegation_binding: req.delegation_binding,
    };

    store::append_to_disk(&state.log_dir, &entry)
        .map_err(|e| internal(format!("disk write failed: {e}")))?;

    // Update in-memory head only after successful disk write.
    head.sequence = sequence;
    head.last_hash = entry_hash.clone();

    tracing::info!(
        trace_id = %req.trace_id,
        sequence,
        event = %req.event,
        entry_hash = %entry_hash,
        "entry appended"
    );

    Ok(Json(AppendResponse {
        trace_id: req.trace_id,
        sequence,
        entry_hash,
        appended_at,
    }))
}

// ── GET /v1/trace/{trace_id} ──────────────────────────────────────────────────

pub async fn get_trace(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Result<Json<TraceResponse>, ApiError> {
    if uuid::Uuid::parse_str(&trace_id).is_err() {
        return Err(bad_request("trace_id must be a valid UUID"));
    }

    let entries = store::read_all(&state.log_dir, &trace_id).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            not_found(format!("trace {trace_id} not found"))
        } else {
            internal(format!("failed to read trace: {e}"))
        }
    })?;

    let trace_entries = entries
        .into_iter()
        .map(|e| TraceEntry {
            sequence: e.sequence,
            event: e.event,
            data: e.data,
            previous_hash: e.previous_hash,
            entry_hash: e.entry_hash,
            appended_at: e.appended_at,
            delegation_binding: e.delegation_binding,
        })
        .collect();

    Ok(Json(TraceResponse {
        trace_id,
        entries: trace_entries,
    }))
}

// ── GET /v1/trace/{trace_id}/verify ───────────────────────────────────────────

pub async fn verify_trace(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Result<Json<VerifyResponse>, ApiError> {
    if uuid::Uuid::parse_str(&trace_id).is_err() {
        return Err(bad_request("trace_id must be a valid UUID"));
    }

    let entries = store::read_all(&state.log_dir, &trace_id).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            not_found(format!("trace {trace_id} not found"))
        } else {
            internal(format!("failed to read trace: {e}"))
        }
    })?;

    let result = chain::verify_chain(&entries);

    tracing::info!(
        trace_id = %trace_id,
        valid = result.valid,
        entries = result.entries,
        broken_at = ?result.broken_at_sequence,
        "trace verified"
    );

    Ok(Json(VerifyResponse {
        trace_id,
        valid: result.valid,
        entries: result.entries,
        broken_at_sequence: result.broken_at_sequence,
    }))
}

// ── GET /v1/trace/{trace_id}/export ──────────────────────────────────────────

pub async fn export_trace(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Result<Json<ExportResponse>, ApiError> {
    if uuid::Uuid::parse_str(&trace_id).is_err() {
        return Err(bad_request("trace_id must be a valid UUID"));
    }

    let entries = store::read_all(&state.log_dir, &trace_id).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            not_found(format!("trace {trace_id} not found"))
        } else {
            internal(format!("failed to read trace: {e}"))
        }
    })?;

    let trace_entries: Vec<TraceEntry> = entries
        .into_iter()
        .map(|e| TraceEntry {
            sequence: e.sequence,
            event: e.event,
            data: e.data,
            previous_hash: e.previous_hash,
            entry_hash: e.entry_hash,
            appended_at: e.appended_at,
            delegation_binding: e.delegation_binding,
        })
        .collect();

    let exported_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    let payload = ExportPayload {
        trace_id: trace_id.clone(),
        entries: trace_entries,
        exported_at,
    };

    // Sign the compact JSON of the payload for tamper-evident compliance export.
    let payload_json = serde_json::to_string(&payload)
        .map_err(|e| internal(format!("failed to serialise payload: {e}")))?;

    let signature = state.signing_key.sign_b64(payload_json.as_bytes());

    tracing::info!(
        trace_id = %trace_id,
        key_fingerprint = %state.signing_key.fingerprint,
        "trace exported and signed"
    );

    Ok(Json(ExportResponse {
        payload,
        signature,
        key_fingerprint: state.signing_key.fingerprint.clone(),
    }))
}

// ── GET /v1/hash/lookup/{hash} ────────────────────────────────────────────────
//
// PCE content hash anchoring: search all trace files for a trace whose
// "begin" event metadata contains the requested content_hash.
// Returns the verdict and proof hash if found.
//
// Performance note: this is a linear scan of JSONL files.
// Adequate for Phase 14 evaluation volumes.  An indexed lookup is Phase 15.

pub async fn hash_lookup(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
) -> Result<Json<HashLookupResponse>, ApiError> {
    if hash.len() < 16 {
        return Err(bad_request(
            "hash must be a SHA-256 hex digest (at least 16 chars)",
        ));
    }

    // List all .jsonl files in the log directory
    let dir_entries = std::fs::read_dir(&state.log_dir)
        .map_err(|e| internal(format!("failed to read log dir: {e}")))?;

    for dir_entry in dir_entries.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }

        // Read all entries in this trace file
        let entries = match store::read_all_path(&path) {
            Ok(e) => e,
            Err(_) => continue,
        };

        // Look for the "begin" entry with matching content_hash in its metadata
        let begin_matches = entries.iter().any(|e| {
            e.event == "trace_begin"
                && e.data
                    .get("content_hash")
                    .and_then(|v| v.as_str())
                    .map(|h| h == hash)
                    .unwrap_or(false)
        });

        if !begin_matches {
            continue;
        }

        // Found a matching trace. Extract trace_id from first entry.
        let trace_id = entries.first().map(|e| e.trace_id.clone());

        // Look for verdict from a ccvl_score or pipeline_complete event
        let verdict_entry = entries
            .iter()
            .find(|e| e.event == "pipeline_complete" || e.event == "ccvl_score");

        let (verdict, proof_hash, evaluated_at) = if let Some(ve) = verdict_entry {
            let v = ve
                .data
                .get("verdict")
                .and_then(|v| v.as_str())
                .or_else(|| ve.data.get("risk_verdict").and_then(|v| v.as_str()))
                .map(String::from);

            let p = ve
                .data
                .get("transaction_proof_hash")
                .or_else(|| ve.data.get("vcp_transaction_hash"))
                .and_then(|v| v.as_str())
                .map(String::from);

            (v, p, Some(ve.appended_at.clone()))
        } else {
            // Trace exists but pipeline did not complete
            let ts = entries.first().map(|e| e.appended_at.clone());
            (None, None, ts)
        };

        return Ok(Json(HashLookupResponse {
            found: true,
            evaluated_at,
            verdict,
            proof_hash,
            trace_id,
        }));
    }

    Ok(Json(HashLookupResponse {
        found: false,
        evaluated_at: None,
        verdict: None,
        proof_hash: None,
        trace_id: None,
    }))
}
