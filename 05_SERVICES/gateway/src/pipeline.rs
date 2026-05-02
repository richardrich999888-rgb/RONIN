//! Pipeline orchestration and HTTP handlers for the gateway.

use crate::clients::{
    call_aip, call_ccvl, call_chrono_log, call_chrono_query, call_prism, call_vcp, check_health,
};
use crate::models::{
    DetectionSummary, GatewayHealth, IdentitySummary, PipelineStatus, ScoringSummary,
    ServiceStatus, SignalSummary, VerifyRequest, VerifyResponse,
};
use crate::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use sha2::{Digest, Sha256};
use std::time::Instant;
use tracing::{error, info};

// ── Error type ────────────────────────────────────────────────────────────────

pub enum PipelineError {
    BadRequest(String),
    UpstreamFailure(String),
}

impl IntoResponse for PipelineError {
    fn into_response(self) -> axum::response::Response {
        match self {
            PipelineError::BadRequest(msg) => (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response(),
            PipelineError::UpstreamFailure(msg) => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": msg })),
            )
                .into_response(),
        }
    }
}

// ── Utility ───────────────────────────────────────────────────────────────────

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

// ── Handlers ──────────────────────────────────────────────────────────────────

/// POST /v1/trust/verify — the main trust pipeline endpoint.
pub async fn handle_verify(
    State(state): State<AppState>,
    Json(req): Json<VerifyRequest>,
) -> Result<Json<VerifyResponse>, PipelineError> {
    let trace_id = uuid::Uuid::new_v4().to_string();
    let t0 = Instant::now();

    info!(trace_id = %trace_id, content_type = %req.content_type, "pipeline start");

    // Validate content type
    if req.content_type != "text" && req.content_type != "image_base64" {
        return Err(PipelineError::BadRequest(format!(
            "unsupported content_type '{}' — must be 'text' or 'image_base64'",
            req.content_type
        )));
    }

    if req.content.is_empty() {
        return Err(PipelineError::BadRequest("content must not be empty".into()));
    }

    // ── Step 1: Compute content hash ─────────────────────────────────────────
    let content_hash = sha256_hex(req.content.as_bytes());

    // ── Step 2: PRISM detection ───────────────────────────────────────────────
    let prism = call_prism(
        &state.http,
        &state.config.prism_url,
        &state.config.hmac_secret,
        &trace_id,
        &req.content,
        &req.content_type,
    )
    .await
    .map_err(|e| {
        error!(trace_id = %trace_id, error = %e, "PRISM call failed");
        PipelineError::UpstreamFailure(e.to_string())
    })?;

    // Verify PRISM computed the same content hash we did
    if prism.content_hash != content_hash && !prism.content_hash.is_empty() {
        error!(
            trace_id = %trace_id,
            gateway_hash = %content_hash,
            prism_hash = %prism.content_hash,
            "content hash mismatch between gateway and PRISM"
        );
        return Err(PipelineError::UpstreamFailure(
            "content hash mismatch — possible content corruption in transit".into(),
        ));
    }

    // ── Step 3: AIP identity binding ─────────────────────────────────────────
    let aip = call_aip(
        &state.http,
        &state.config.aip_url,
        &state.config.hmac_secret,
        &trace_id,
        &content_hash,
    )
    .await
    .map_err(|e| {
        error!(trace_id = %trace_id, error = %e, "AIP call failed");
        PipelineError::UpstreamFailure(e.to_string())
    })?;

    // ── Step 4: CCVL trust scoring ────────────────────────────────────────────
    let ccvl = call_ccvl(
        &state.http,
        &state.config.ccvl_url,
        &state.config.hmac_secret,
        &trace_id,
        &prism,
        &aip.identity_token,
    )
    .await
    .map_err(|e| {
        error!(trace_id = %trace_id, error = %e, "CCVL call failed");
        PipelineError::UpstreamFailure(e.to_string())
    })?;

    // ── Step 5: VCP proof generation ──────────────────────────────────────────
    let vcp = call_vcp(
        &state.http,
        &state.config.vcp_url,
        &state.config.hmac_secret,
        &trace_id,
        &content_hash,
        &aip.identity_token,
        prism.ensemble_score,
        &ccvl.verdict,
        ccvl.trust_score,
    )
    .await
    .map_err(|e| {
        error!(trace_id = %trace_id, error = %e, "VCP call failed");
        PipelineError::UpstreamFailure(e.to_string())
    })?;

    // ── Step 6: Chrono audit log (best-effort) ────────────────────────────────
    let signals_json = serde_json::json!({
        "content_hash": content_hash,
        "detection": {
            "cape_score": prism.cape_score,
            "eacd_score": prism.eacd_score,
            "mpcv_score": prism.mpcv_score,
            "ensemble_score": prism.ensemble_score,
            "word_count": prism.word_count,
        },
        "identity_token": aip.identity_token,
        "trust_score": ccvl.trust_score,
        "confidence": ccvl.confidence,
        "proof_hash": vcp.proof_hash,
        "chain_hash": vcp.chain_hash,
        "canonical_input": vcp.canonical_input,
    });

    let audit_log_id = call_chrono_log(
        &state.http,
        &state.config.chrono_url,
        &state.config.hmac_secret,
        &trace_id,
        &ccvl.verdict,
        ccvl.trust_score,
        &vcp.proof_hash,
        &signals_json,
    )
    .await;

    let processing_ms = t0.elapsed().as_millis() as u64;

    info!(
        trace_id = %trace_id,
        verdict = %ccvl.verdict,
        trust_score = ccvl.trust_score,
        proof_hash = %vcp.proof_hash,
        audit_log_id,
        processing_ms,
        "pipeline complete"
    );

    Ok(Json(VerifyResponse {
        trace_id,
        verdict: ccvl.verdict.clone(),
        trust_score: ccvl.trust_score,
        confidence: ccvl.confidence,
        proof_hash: vcp.proof_hash,
        chain_hash: vcp.chain_hash,
        audit_log_id,
        signals: SignalSummary {
            detection: DetectionSummary {
                cape_score: prism.cape_score,
                eacd_score: prism.eacd_score,
                mpcv_score: prism.mpcv_score,
                ensemble_score: prism.ensemble_score,
                content_hash: content_hash.clone(),
                word_count: prism.word_count,
                insufficient_data: prism.insufficient_data,
            },
            identity: IdentitySummary {
                identity_token: aip.identity_token,
                public_key: aip.public_key,
                issued_at: aip.issued_at,
                content_hash,
            },
            scoring: ScoringSummary {
                detection_component: ccvl.detection_component,
                provenance_component: ccvl.provenance_component,
                watermark_component: ccvl.watermark_component,
            },
        },
        processing_ms,
    }))
}

/// GET /v1/audit/:trace_id — proxy audit log query to Chrono with signing.
pub async fn handle_audit(
    State(state): State<AppState>,
    Path(trace_id): Path<String>,
) -> impl IntoResponse {
    match call_chrono_query(
        &state.http,
        &state.config.chrono_url,
        &state.config.hmac_secret,
        &trace_id,
    )
    .await
    {
        Ok(resp) => (StatusCode::OK, Json(serde_json::to_value(resp).unwrap())).into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

/// GET /v1/status — check health of all upstream services.
pub async fn handle_status(State(state): State<AppState>) -> Json<PipelineStatus> {
    let service_urls = [
        ("prism", state.config.prism_url.as_str()),
        ("aip", state.config.aip_url.as_str()),
        ("ccvl", state.config.ccvl_url.as_str()),
        ("vcp", state.config.vcp_url.as_str()),
        ("chrono", state.config.chrono_url.as_str()),
    ];

    let mut statuses = Vec::with_capacity(service_urls.len());

    for (name, base_url) in &service_urls {
        let health_url = format!("{}/health", base_url);
        let healthy = check_health(&state.http, &health_url).await;
        statuses.push(ServiceStatus {
            service: name.to_string(),
            healthy,
            url: base_url.to_string(),
        });
    }

    let all_healthy = statuses.iter().all(|s| s.healthy);

    Json(PipelineStatus {
        all_healthy,
        services: statuses,
        checked_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    })
}

/// GET /health — gateway liveness check.
pub async fn handle_health() -> Json<GatewayHealth> {
    Json(GatewayHealth {
        status: "ok",
        service: "gateway",
        version: env!("CARGO_PKG_VERSION"),
    })
}
