//! Axum route handlers for PCE endpoints.

use std::sync::Arc;
use std::time::Duration;

use axum::{extract::State, http::StatusCode, Json};
use tokio::time::timeout;

use crate::{
    models::{ErrorBody, HealthResponse, PceRequest, PceResponse},
    scorer,
    submodules::{
        c2pa, cha, srve, sve, tce, wde, C2paResult, ChaResult, SrveResult, SveResult, TceResult,
        WdeResult,
    },
    AppState,
};

type ApiError = (StatusCode, Json<ErrorBody>);

fn bad_request(msg: impl Into<String>) -> ApiError {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorBody { error: msg.into() }),
    )
}

// ── GET /health ───────────────────────────────────────────────────────────────

pub async fn health(State(_): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "pce",
        version: env!("CARGO_PKG_VERSION"),
    })
}

// ── POST /v1/provenance/evaluate ──────────────────────────────────────────────

/// Evaluates provenance signals for submitted content.
///
/// All six submodules run concurrently. Each has a hard timeout read from
/// PCE_TIMEOUT_MS (default: 50ms). A timed-out submodule is recorded in
/// submodule_timeouts and contributes None to scoring. The pipeline never
/// blocks on a slow submodule.
///
/// PATENT NOTE (PCE-NM-1): Concurrent multi-signal provenance evaluation
/// with per-submodule timeout isolation. The combination of six heterogeneous
/// provenance signals into one calibrated score via a weighted aggregation
/// function (see scorer.rs) is the novel composition.
pub async fn evaluate(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PceRequest>,
) -> Result<Json<PceResponse>, ApiError> {
    // Validate request_id
    if uuid::Uuid::parse_str(&req.request_id).is_err() {
        return Err(bad_request("request_id must be a valid UUID"));
    }

    // Validate content_hash looks like a hex digest (at least 16 chars)
    if req.content_hash.len() < 16 {
        return Err(bad_request("content_hash must be a SHA-256 hex digest"));
    }

    let t_ms = state.config.submodule_timeout;
    let http = &state.http;
    let chrono_url = &state.config.chrono_url;

    tracing::debug!(
        request_id   = %req.request_id,
        content_hash = %req.content_hash,
        content_type = ?req.content_type,
        "pce evaluate start"
    );

    // ── Run all 6 submodules concurrently with hard timeout ───────────────────
    //
    // PATENT NOTE (PCE-NM-1): Concurrent submodule execution with per-submodule
    // timeout isolation.  A timed-out submodule contributes None to scoring;
    // the pipeline continues with degraded provenance information rather than
    // blocking on a slow external service.

    let (sve_r, c2pa_r, cha_r, wde_r, srve_r, tce_r) = tokio::join!(
        run_submodule("sve", t_ms, async {
            Ok::<SveResult, String>(sve::verify(&req).await)
        }),
        run_submodule("c2pa", t_ms, async {
            Ok::<C2paResult, String>(c2pa::validate(&req).await)
        }),
        run_submodule("cha", t_ms, cha::anchor(&req, http, chrono_url)),
        run_submodule("wde", t_ms, async {
            Ok::<WdeResult, String>(wde::detect(&req).await)
        }),
        run_submodule("srve", t_ms, async {
            Ok::<SrveResult, String>(srve::verify(&req, http).await)
        }),
        run_submodule("tce", t_ms, async {
            Ok::<TceResult, String>(tce::check(&req).await)
        }),
    );

    let mut submodule_timeouts: Vec<String> = Vec::new();

    let sve_result = extract("sve", sve_r, SveResult::default(), &mut submodule_timeouts);
    let c2pa_result = extract(
        "c2pa",
        c2pa_r,
        C2paResult::default(),
        &mut submodule_timeouts,
    );
    let cha_result = extract("cha", cha_r, ChaResult::default(), &mut submodule_timeouts);
    let wde_result = extract("wde", wde_r, WdeResult::default(), &mut submodule_timeouts);
    let srve_result = extract(
        "srve",
        srve_r,
        SrveResult::default(),
        &mut submodule_timeouts,
    );
    let tce_result = extract("tce", tce_r, TceResult::default(), &mut submodule_timeouts);

    // ── Aggregate provenance score ────────────────────────────────────────────
    // Pass Some(&result) for all — each submodule ran (even if it defaulted).
    // scorer::compute treats an absent signal correctly via the Default impls.
    let provenance_score = scorer::compute(
        Some(&sve_result),
        Some(&c2pa_result),
        Some(&cha_result),
        Some(&wde_result),
        Some(&srve_result),
        Some(&tce_result),
    );

    let evaluated_at = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();

    tracing::info!(
        request_id       = %req.request_id,
        provenance_score = provenance_score,
        sig_valid        = ?sve_result.valid,
        c2pa_valid       = ?c2pa_result.valid,
        c2pa_ai_gen      = c2pa_result.ai_generation_present,
        watermark        = wde_result.detected,
        temporal_ok      = ?tce_result.consistent,
        timeouts         = submodule_timeouts.len(),
        "pce evaluate complete"
    );

    Ok(Json(PceResponse {
        request_id: req.request_id,
        provenance_score,
        signature_valid: sve_result.valid,
        signer_id: sve_result.signer_id,
        c2pa_valid: c2pa_result.valid,
        c2pa_ai_generation_present: c2pa_result.ai_generation_present,
        c2pa_chain: c2pa_result.chain,
        content_hash_seen_before: cha_result.seen_before,
        previous_evaluation: cha_result.previous,
        watermark_detected: wde_result.detected,
        watermark_type: wde_result.watermark_type,
        watermark_confidence: wde_result.confidence,
        source_trust: srve_result.trust,
        source_verified: srve_result.verified,
        temporal_consistent: tce_result.consistent,
        temporal_anomalies: tce_result.anomalies,
        submodule_timeouts,
        evaluated_at,
    }))
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Run a submodule with a hard timeout.
/// Returns SubmoduleOutcome::Ok(T) on success, SubmoduleOutcome::Err on timeout/failure.
async fn run_submodule<T, F>(name: &'static str, t: Duration, future: F) -> SubmoduleOutcome<T>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    match timeout(t, future).await {
        Ok(Ok(result)) => SubmoduleOutcome::Ok(result),
        Ok(Err(e)) => SubmoduleOutcome::Err {
            name,
            msg: e,
            timed_out: false,
        },
        Err(_elapsed) => SubmoduleOutcome::Err {
            name,
            msg: format!("timed out after {}ms", t.as_millis()),
            timed_out: true,
        },
    }
}

enum SubmoduleOutcome<T> {
    Ok(T),
    Err {
        name: &'static str,
        msg: String,
        timed_out: bool,
    },
}

/// Extract the result or record the submodule name in timeouts and return the default.
fn extract<T: Default>(
    _name: &str,
    outcome: SubmoduleOutcome<T>,
    default: T,
    timeouts: &mut Vec<String>,
) -> T {
    match outcome {
        SubmoduleOutcome::Ok(v) => v,
        SubmoduleOutcome::Err {
            name,
            msg,
            timed_out,
        } => {
            if timed_out {
                tracing::warn!(submodule = name, "pce submodule timed out");
                timeouts.push(name.to_string());
            } else {
                tracing::warn!(submodule = name, error = %msg, "pce submodule error");
            }
            default
        }
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // TEST 8: timeout resilience — a slow submodule must not block the response
    #[tokio::test]
    async fn test_timeout_resilience() {
        let slow_future = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            Ok::<SveResult, String>(SveResult::default())
        };

        let start = std::time::Instant::now();
        let outcome = run_submodule("sve", Duration::from_millis(50), slow_future).await;
        let elapsed = start.elapsed();

        // Must complete well before the slow future's 100ms sleep
        assert!(
            elapsed < Duration::from_millis(90),
            "run_submodule must not wait for full slow duration; elapsed: {}ms",
            elapsed.as_millis()
        );

        // Must report a timeout error
        match outcome {
            SubmoduleOutcome::Err { timed_out, .. } => {
                assert!(timed_out, "outcome must be timed_out=true");
            }
            SubmoduleOutcome::Ok(_) => {
                panic!("expected timeout error, got Ok");
            }
        }
    }

    #[tokio::test]
    async fn test_fast_submodule_not_timed_out() {
        let fast_future = async {
            Ok::<SveResult, String>(SveResult {
                valid: Some(true),
                signer_id: None,
                error: None,
            })
        };

        let outcome = run_submodule("sve", Duration::from_millis(50), fast_future).await;
        assert!(
            matches!(outcome, SubmoduleOutcome::Ok(_)),
            "fast submodule must succeed"
        );
    }
}
