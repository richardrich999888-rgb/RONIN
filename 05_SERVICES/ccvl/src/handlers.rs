//! Axum route handlers for all CCVL endpoints.

use axum::{extract::State, http::StatusCode, Json};

use crate::{
    config::Weights,
    models::{
        ErrorBody, HealthResponse, ScoreRequest, ScoreResponse, WeightBreakdown, WeightsSnapshot,
    },
    scoring::{self, PceSignals},
};

type ApiError = (StatusCode, Json<ErrorBody>);

fn bad_request(msg: impl Into<String>) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorBody { error: msg.into() }),
    )
}

// ── GET /health ───────────────────────────────────────────────────────────────

pub async fn health(State(w): State<Weights>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "ccvl",
        version: env!("CARGO_PKG_VERSION"),
        weights: WeightsSnapshot {
            prism_weight: w.prism_weight,
            identity_bonus: w.identity_bonus,
            video_penalty: w.video_penalty,
            audio_penalty: w.audio_penalty,
        },
    })
}

// ── POST /v1/score ────────────────────────────────────────────────────────────

pub async fn score(
    State(weights): State<Weights>,
    Json(req): Json<ScoreRequest>,
) -> Result<Json<ScoreResponse>, ApiError> {
    // Validate: request_id must be a UUID
    if uuid::Uuid::parse_str(&req.request_id).is_err() {
        return Err(bad_request("request_id must be a valid UUID"));
    }

    // Validate: prism_score must be a finite number
    if !req.prism_score.is_finite() {
        return Err(bad_request("prism_score must be a finite number"));
    }

    tracing::debug!(
        request_id = %req.request_id,
        prism_score = req.prism_score,
        aip_verified = req.aip_verified,
        content_type = %req.content_type,
        entropy = req.signals.entropy_score,
        sentence_variance = req.signals.sentence_variance,
        repetition = req.signals.repetition_score,
        structure = req.signals.structure_score,
        "scoring request"
    );

    let pce = PceSignals {
        provenance_score: req.pce_provenance_score,
        watermark_detected: req.pce_watermark_detected,
        c2pa_ai_generation: req.pce_c2pa_ai_generation,
        temporal_consistent: req.pce_temporal_consistent,
        neca_ai_score: req.neca_ai_score,
    };

    let bd = scoring::score(
        req.prism_score,
        req.aip_verified,
        &req.content_type,
        &weights,
        &req.signals,
        &pce,
    );

    let computed_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    tracing::info!(
        request_id = %req.request_id,
        ccvl_score = bd.ccvl_score,
        verdict = ?bd.verdict,
        confidence = bd.confidence,
        risk_level = %bd.risk_level,
        final_score = bd.final_score,
        computed_at = %computed_at,
        "score computed"
    );

    Ok(Json(ScoreResponse {
        request_id: req.request_id,
        ccvl_score: bd.ccvl_score,
        weight_breakdown: WeightBreakdown {
            prism_weight: bd.prism_weight_used,
            identity_weight: bd.identity_contribution,
            content_type_penalty: bd.content_penalty_applied,
        },
        computed_at,
        verdict: bd.verdict,
        confidence: bd.confidence,
        risk_level: bd.risk_level,
        explanation: bd.explanation,
        final_score: bd.final_score,
        // Phase 16: echo NECA sub-signals back to gateway
        neca_score: req.neca_ai_score,
        entropy_variance: req.neca_token_entropy.unwrap_or(0.0),
        free_energy: req.neca_free_energy.unwrap_or(0.0),
    }))
}
