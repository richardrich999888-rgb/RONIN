//! Axum route handlers for all VCP endpoints.

use axum::{extract::Query, http::StatusCode, Json};

use crate::{
    models::{
        ErrorBody, GenerateRequest, GenerateResponse, HealthResponse, VerifyQuery, VerifyResponse,
    },
    proof,
};

type ApiError = (StatusCode, Json<ErrorBody>);

fn bad_request(msg: impl Into<String>) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorBody { error: msg.into() }),
    )
}

// ── GET /health ───────────────────────────────────────────────────────────────

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "vcp",
        version: env!("CARGO_PKG_VERSION"),
        hash_algorithm: "SHA3-256",
    })
}

// ── POST /v1/proof/generate ───────────────────────────────────────────────────

pub async fn generate(
    Json(req): Json<GenerateRequest>,
) -> Result<Json<GenerateResponse>, ApiError> {
    // Validate: request_id must be a UUID
    if uuid::Uuid::parse_str(&req.request_id).is_err() {
        return Err(bad_request("request_id must be a valid UUID"));
    }

    // Validate: prism_score must be finite
    if !req.prism_score.is_finite() {
        return Err(bad_request("prism_score must be a finite number"));
    }

    // Validate: ccvl_score must be finite
    if !req.ccvl_score.is_finite() {
        return Err(bad_request("ccvl_score must be a finite number"));
    }

    // Validate: content_hash looks like a SHA-256 hex string (64 hex chars)
    if req.content_hash.len() != 64 || !req.content_hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad_request(
            "content_hash must be a 64-character lowercase hex string (SHA-256)",
        ));
    }

    tracing::debug!(request_id = %req.request_id, "generating proof");

    // ── Step 1: content-classification hash (deterministic, no session data) ──
    // PATENT NOTE: This hash is the cryptographic proof that a specific
    // AI inference (identified by content_hash + model_version) produced
    // a specific result (prism_score + ccvl_score). It contains no
    // timestamp or session data, so the same content evaluated by the
    // same model always produces the same hash. This is the tamper-
    // evidence claim in the VCP patent (NM-4 through NM-6).
    let canonical_input = proof::content_classification_canonical(
        &req.content_hash,
        req.prism_score,
        req.ccvl_score,
        &req.prism_model_version,
    );
    let content_classification_hash = proof::content_classification_hash(
        &req.content_hash,
        req.prism_score,
        req.ccvl_score,
        &req.prism_model_version,
    );

    // ── Step 2: transaction proof hash (per-evaluation anchor) ────────────────
    // Builds over content_classification_hash + temporal identifiers.
    // Differs per evaluation even for identical content — used to anchor
    // this specific instance in the Chrono append-only audit log.
    let transaction_proof_hash = proof::compute_transaction_proof_hash(
        &content_classification_hash,
        &req.timestamp,
        &req.request_id,
    );

    let generated_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    tracing::info!(
        request_id                 = %req.request_id,
        content_classification     = %content_classification_hash,
        transaction_proof_hash     = %transaction_proof_hash,
        model_version              = %req.prism_model_version,
        generated_at               = %generated_at,
        "proof generated"
    );

    Ok(Json(GenerateResponse {
        content_classification_hash,
        transaction_proof_hash,
        canonical_input,
        model_version: req.prism_model_version,
        generated_at,
    }))
}

// ── GET /v1/proof/verify ──────────────────────────────────────────────────────

pub async fn verify(Query(q): Query<VerifyQuery>) -> Json<VerifyResponse> {
    let valid = proof::verify(&q.content_classification_hash, &q.canonical_input);

    tracing::debug!(
        valid,
        content_classification_hash = %q.content_classification_hash,
        "proof verify"
    );

    Json(VerifyResponse {
        valid,
        hash_type: "content_classification".to_owned(),
    })
}
