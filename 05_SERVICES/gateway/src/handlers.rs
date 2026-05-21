//! Axum route handlers for the gateway.
//!
//! Public surface:
//!   POST /v1/trust/evaluate     — full pipeline orchestration
//!   GET  /v1/audit/{id}         — proxy to Chrono GET /v1/trace/{id}
//!   GET  /v1/audit/{id}/verify  — proxy to Chrono GET /v1/trace/{id}/verify
//!   GET  /v1/audit/{id}/export  — proxy to Chrono GET /v1/trace/{id}/export
//!   GET  /health

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{Multipart, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use hmac::{Hmac, Mac};
use kairon_contracts::{
    ComponentScores, EvidenceBlock, KtsAudit, KtsDecision, KtsEvidenceBlock, KtsExplainability,
    KtsIdentity, KtsPolicy, KtsProof, KtsProvenance, KtsProvenanceFlags, KtsResponseV1,
    KtsSignalBlock, ProofBlock, RiskSignals, ScoreSignals, TrustResponse, Verdict,
};
use kairon_eee::{EeeInput, PrismSignalsIn};
use kairon_policy::{PolicyInput, PolicyOverride};
use sha2::{Digest, Sha256};

use crate::{
    clients::{self, ClientError},
    kts,
    models::{
        DelegationBinding, ErrorBody, FullHealthResponse, HealthResponse, NecaAnalyzeRequest,
        PceEvaluateRequest, PceMetadata, PipelineInfo,
    },
    AppState,
};

// ── Pipeline error type ───────────────────────────────────────────────────────

pub enum GatewayError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    RateLimited(String),
    Upstream {
        service: &'static str,
        message: String,
    },
    Timeout {
        service: &'static str,
    },
}

impl std::fmt::Display for GatewayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadRequest(m) => write!(f, "bad request: {m}"),
            Self::Unauthorized(m) => write!(f, "unauthorized: {m}"),
            Self::Forbidden(m) => write!(f, "forbidden: {m}"),
            Self::RateLimited(m) => write!(f, "rate limited: {m}"),
            Self::Upstream { service, message } => write!(f, "{service}: {message}"),
            Self::Timeout { service } => write!(f, "{service}: timeout after 30s"),
        }
    }
}

impl IntoResponse for GatewayError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            Self::BadRequest(m) => (StatusCode::BAD_REQUEST, m.clone()),
            Self::Unauthorized(m) => (StatusCode::UNAUTHORIZED, m.clone()),
            Self::Forbidden(m) => (StatusCode::FORBIDDEN, m.clone()),
            Self::RateLimited(m) => (StatusCode::TOO_MANY_REQUESTS, m.clone()),
            Self::Timeout { service } => (
                StatusCode::GATEWAY_TIMEOUT,
                format!("{service}: upstream request timed out"),
            ),
            Self::Upstream { service, message } => {
                (StatusCode::BAD_GATEWAY, format!("{service}: {message}"))
            }
        };
        tracing::error!(status = status.as_u16(), error = %self, "gateway error");
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}

impl From<ClientError> for GatewayError {
    fn from(e: ClientError) -> Self {
        Self::Upstream {
            service: e.service,
            message: e.message,
        }
    }
}

// ── Timeout wrapper ───────────────────────────────────────────────────────────

async fn with_timeout<F, T>(
    future: F,
    timeout: Duration,
    service: &'static str,
) -> Result<T, GatewayError>
where
    F: std::future::Future<Output = Result<T, ClientError>>,
{
    match tokio::time::timeout(timeout, future).await {
        Err(_elapsed) => Err(GatewayError::Timeout { service }),
        Ok(Err(e)) => Err(GatewayError::Upstream {
            service: e.service,
            message: e.message,
        }),
        Ok(Ok(v)) => Ok(v),
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Decode the JWT payload segment to extract the `jti` claim.
/// Safe because AIP has already verified the signature.
fn extract_jti(token: &str) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};

    let jti = token
        .split('.')
        .nth(1)
        .and_then(|payload| URL_SAFE_NO_PAD.decode(payload).ok())
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|v| v.get("jti").and_then(|j| j.as_str()).map(String::from));

    match jti {
        Some(id) => id,
        None => {
            tracing::warn!("agent token missing 'jti' claim — using random UUID for trace correlation");
            uuid::Uuid::new_v4().to_string()
        }
    }
}

fn bad_request(msg: impl Into<String>) -> GatewayError {
    GatewayError::BadRequest(msg.into())
}

fn is_true(v: Option<bool>, default: bool) -> bool {
    v.unwrap_or(default)
}

fn hmac_sha256_hex(secret: &str, payload: &str) -> String {
    let mut mac: Hmac<Sha256> =
        Hmac::new_from_slice(secret.as_bytes()).expect("HMAC key creation must succeed");
    mac.update(payload.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Reject webhook URLs that point to private/loopback addresses (SSRF prevention).
fn validate_webhook_url(url_str: &str) -> Result<(), GatewayError> {
    use std::net::IpAddr;

    let parsed = url::Url::parse(url_str)
        .map_err(|_| bad_request("webhook_url: invalid URL format"))?;

    match parsed.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(bad_request(format!(
                "webhook_url: scheme '{scheme}' not allowed (use http or https)"
            )))
        }
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| bad_request("webhook_url: missing host"))?;

    if matches!(host, "localhost" | "localhost.localdomain") {
        return Err(bad_request("webhook_url: private/loopback hosts not allowed"));
    }

    if let Ok(ip) = host.parse::<IpAddr>() {
        let blocked = match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_broadcast()
                    || v4.is_documentation()
                    || v4.is_unspecified()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || v6.is_multicast()
                    || (v6.segments()[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
                    || (v6.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
            }
        };
        if blocked {
            return Err(bad_request(
                "webhook_url: private/loopback addresses not allowed",
            ));
        }
    }

    Ok(())
}

async fn dispatch_webhook(
    http: reqwest::Client,
    webhook_url: String,
    payload: serde_json::Value,
    trace_id: String,
    signing_secret: String,
    max_retries: u32,
    timeout_ms: u64,
) {
    let body = payload.to_string();
    let mut attempt: u32 = 0;
    let max_attempts = max_retries.saturating_add(1);

    while attempt < max_attempts {
        let ts = chrono::Utc::now().timestamp_millis().to_string();
        let sig_payload = format!("{ts}.{body}");
        let sig = hmac_sha256_hex(&signing_secret, &sig_payload);

        let req = http
            .post(&webhook_url)
            .header("Content-Type", "application/json")
            .header("X-Kairon-Webhook-Timestamp", ts)
            .header("X-Kairon-Webhook-Signature", sig)
            .header("X-Kairon-Trace-Id", trace_id.clone())
            .body(body.clone());

        let sent = tokio::time::timeout(Duration::from_millis(timeout_ms), req.send()).await;
        match sent {
            Ok(Ok(resp)) if resp.status().is_success() => {
                tracing::info!(trace_id = %trace_id, attempt, "webhook delivered");
                return;
            }
            Ok(Ok(resp)) => {
                tracing::warn!(
                    trace_id = %trace_id,
                    attempt,
                    status = resp.status().as_u16(),
                    "webhook delivery failed"
                );
            }
            Ok(Err(e)) => {
                tracing::warn!(trace_id = %trace_id, attempt, error = %e, "webhook request error");
            }
            Err(_) => {
                tracing::warn!(trace_id = %trace_id, attempt, "webhook timed out");
            }
        }

        if attempt + 1 < max_attempts {
            let delay_ms = match attempt {
                0 => 250,
                1 => 500,
                _ => 1000,
            };
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        attempt += 1;
    }
}

// ── GET /health ───────────────────────────────────────────────────────────────

pub async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: "gateway",
        version: env!("CARGO_PKG_VERSION"),
        pipeline: PipelineInfo {
            aip_url: state.config.aip_url.clone(),
            ccvl_url: state.config.ccvl_url.clone(),
            vcp_url: state.config.vcp_url.clone(),
            chrono_url: state.config.chrono_url.clone(),
            prism_url: state.config.prism_url.clone(),
            pce_url: state.config.pce_url.clone(),
            neca_url: state.config.neca_url.clone(),
        },
    })
}

// ── GET /v1/health/full ───────────────────────────────────────────────────────

pub async fn health_full(State(state): State<Arc<AppState>>) -> Json<FullHealthResponse> {
    // Probe all 7 internal services concurrently with a 5-second timeout each.
    let (prism_ok, pce_ok, neca_ok, aip_ok, ccvl_ok, vcp_ok, chrono_ok) = tokio::join!(
        probe_health(&state.http, &state.config.prism_url),
        probe_health(&state.http, &state.config.pce_url),
        probe_health(&state.http, &state.config.neca_url),
        probe_health(&state.http, &state.config.aip_url),
        probe_health(&state.http, &state.config.ccvl_url),
        probe_health(&state.http, &state.config.vcp_url),
        probe_health(&state.http, &state.config.chrono_url),
    );

    let all_ok = prism_ok && pce_ok && neca_ok && aip_ok && ccvl_ok && vcp_ok && chrono_ok;

    Json(FullHealthResponse {
        gateway: "ok",
        prism: svc_status(prism_ok),
        pce: svc_status(pce_ok),
        neca: svc_status(neca_ok),
        aip: svc_status(aip_ok),
        ccvl: svc_status(ccvl_ok),
        vcp: svc_status(vcp_ok),
        chrono: svc_status(chrono_ok),
        overall: if all_ok { "healthy" } else { "degraded" },
    })
}

fn svc_status(ok: bool) -> &'static str {
    if ok {
        "ok"
    } else {
        "degraded"
    }
}

/// Probe a single service /health endpoint.  Returns true on HTTP 200.
async fn probe_health(client: &reqwest::Client, base_url: &str) -> bool {
    let url = format!("{base_url}/health");
    match tokio::time::timeout(Duration::from_secs(5), client.get(&url).send()).await {
        Ok(Ok(resp)) => resp.status().is_success(),
        _ => false,
    }
}

// ── POST /v1/trust/evaluate ───────────────────────────────────────────────────

pub async fn evaluate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<Json<TrustResponse>, GatewayError> {
    let t0 = Instant::now();
    let timeout = state.config.service_timeout;
    let http = &state.http;

    // ── Step 1: Validate API key ──────────────────────────────────────────────
    let api_key = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if !state.config.is_valid_key(api_key) {
        return Err(GatewayError::Unauthorized(
            "invalid or missing X-API-Key".to_owned(),
        ));
    }

    if !state.rate_limiter.check(api_key) {
        return Err(GatewayError::RateLimited(
            "rate limit exceeded: 100 requests per minute per API key".to_owned(),
        ));
    }

    // ── Parse multipart fields ────────────────────────────────────────────────
    let mut content_bytes: Option<Vec<u8>> = None;
    let mut content_type_field: Option<String> = None;
    let mut agent_token_field: Option<String> = None;
    // PCE provenance metadata (all optional)
    let mut pce_signature: Option<String> = None;
    let mut pce_public_key: Option<String> = None;
    let mut pce_signer_id: Option<String> = None;
    let mut pce_c2pa_manifest: Option<String> = None;
    let mut pce_source_url: Option<String> = None;
    let mut pce_claimed_timestamp: Option<String> = None;
    let mut pce_exif_timestamp: Option<String> = None;
    // NM-A4 delegation binding (both required together)
    let mut delegation_id_field: Option<String> = None;
    let mut delegatee_id_field: Option<String> = None;
    // Compatibility / protocol mode
    let mut legacy_mode_field: Option<bool> = None;
    let mut kts_mode_field: Option<bool> = None;
    // Dynamic policy override + webhook callback config
    let mut policy_override_field: Option<String> = None;
    let mut webhook_url_field: Option<String> = None;
    let mut webhook_retries_field: Option<u32> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| bad_request("malformed multipart body"))?
    {
        match field.name().unwrap_or("") {
            "content" => {
                content_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|_| bad_request("failed to read content field"))?
                        .to_vec(),
                );
            }
            "content_type" => {
                content_type_field = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| bad_request("failed to read content_type field"))?,
                );
            }
            "agent_token" => {
                agent_token_field = Some(
                    field
                        .text()
                        .await
                        .map_err(|_| bad_request("failed to read agent_token field"))?,
                );
            }
            // PCE provenance metadata fields
            "signature" => {
                pce_signature = field.text().await.ok();
            }
            "public_key" => {
                pce_public_key = field.text().await.ok();
            }
            "signer_id" => {
                pce_signer_id = field.text().await.ok();
            }
            "c2pa_manifest" => {
                pce_c2pa_manifest = field.text().await.ok();
            }
            "source_url" => {
                pce_source_url = field.text().await.ok();
            }
            "claimed_timestamp" => {
                pce_claimed_timestamp = field.text().await.ok();
            }
            "exif_timestamp" => {
                pce_exif_timestamp = field.text().await.ok();
            }
            // NM-A4 delegation
            "delegation_id" => {
                delegation_id_field = field.text().await.ok();
            }
            "delegatee_id" => {
                delegatee_id_field = field.text().await.ok();
            }
            // Compatibility mode flags
            "legacy_mode" => {
                legacy_mode_field = field
                    .text()
                    .await
                    .ok()
                    .and_then(|t| kts::bool_from_text(&t));
            }
            "kts_mode" => {
                kts_mode_field = field
                    .text()
                    .await
                    .ok()
                    .and_then(|t| kts::bool_from_text(&t));
            }
            // Dynamic policy / webhook options
            "policy_override" => {
                policy_override_field = field.text().await.ok();
            }
            "webhook_url" => {
                webhook_url_field = field.text().await.ok();
            }
            "webhook_retries" => {
                webhook_retries_field = field.text().await.ok().and_then(|t| t.parse::<u32>().ok());
            }
            _ => {} // ignore unknown fields
        }
    }

    let content =
        content_bytes.ok_or_else(|| bad_request("missing required multipart field: content"))?;
    let content_type = content_type_field
        .ok_or_else(|| bad_request("missing required multipart field: content_type"))?;
    let agent_token = agent_token_field
        .ok_or_else(|| bad_request("missing required multipart field: agent_token"))?;

    // Build PCE metadata from parsed fields
    let pce_metadata = PceMetadata {
        signature: pce_signature,
        public_key: pce_public_key,
        signer_id: pce_signer_id,
        c2pa_manifest: pce_c2pa_manifest,
        source_url: pce_source_url,
        claimed_timestamp: pce_claimed_timestamp,
        exif_timestamp: pce_exif_timestamp,
    };

    // Build delegation binding if both fields were supplied
    let delegation_binding: Option<DelegationBinding> =
        match (delegation_id_field, delegatee_id_field) {
            (Some(did), Some(dee)) => Some(DelegationBinding {
                delegation_id: did,
                delegatee_id: dee,
            }),
            _ => None,
        };

    let legacy_mode = is_true(legacy_mode_field, false);
    let kts_mode = if legacy_mode {
        is_true(kts_mode_field, false)
    } else {
        is_true(kts_mode_field, true)
    };

    let client_id = headers
        .get("x-kairon-client-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    let policy_override: Option<PolicyOverride> = match policy_override_field {
        Some(raw) if !raw.trim().is_empty() => {
            if raw.len() > 16_384 {
                return Err(bad_request("policy_override exceeds 16 KB limit"));
            }
            Some(
                serde_json::from_str(raw.trim())
                    .map_err(|_| bad_request("invalid policy_override JSON"))?,
            )
        }
        _ => None,
    };

    let webhook_url = webhook_url_field
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty());

    if let Some(ref url) = webhook_url {
        validate_webhook_url(url)?;
    }
    let webhook_retries = webhook_retries_field.unwrap_or(state.config.webhook_max_retries);

    if !["image", "video", "text", "audio"].contains(&content_type.as_str()) {
        return Err(bad_request(format!(
            "content_type must be image|video|text|audio, got: {content_type}"
        )));
    }

    // ── Step 2: Verify agent_token via AIP ───────────────────────────────────
    let aip_resp = with_timeout(
        clients::verify_aip(http, &state.config.aip_url, &agent_token),
        timeout,
        "aip",
    )
    .await?;

    if !aip_resp.valid {
        return Err(GatewayError::Forbidden(format!(
            "agent token rejected: {}",
            aip_resp
                .reason
                .unwrap_or_else(|| "unknown reason".to_owned())
        )));
    }

    // ── Step 3: Compute SHA-256 of content bytes ──────────────────────────────
    let content_hash = sha256_hex(&content);
    let request_id = uuid::Uuid::new_v4().to_string();
    let trace_id = uuid::Uuid::new_v4().to_string();
    let evaluation_ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let aip_token_jti = extract_jti(&agent_token);

    tracing::info!(
        request_id = %request_id,
        trace_id   = %trace_id,
        content_type = %content_type,
        content_bytes = content.len(),
        agent_id   = %aip_resp.agent_id,
        "pipeline start"
    );

    // ── Step 4: Begin Chrono trace ────────────────────────────────────────────
    with_timeout(
        clients::begin_chrono(
            http,
            &state.config.chrono_url,
            &trace_id,
            serde_json::json!({
                "request_id":   request_id,
                "agent_id":     aip_resp.agent_id,
                "content_type": content_type,
                "content_hash": content_hash,
            }),
        ),
        timeout,
        "chrono",
    )
    .await?;

    // After trace is open, append an error entry before returning any failure.
    let chrono_url = state.config.chrono_url.clone();
    let tid = trace_id.clone();

    macro_rules! append_or_log {
        ($event:expr, $data:expr) => {{
            if let Err(e) = clients::append_chrono(http, &chrono_url, &tid, $event, $data, None).await {
                tracing::warn!(error = %e, event = $event, "chrono append failed (non-fatal)");
            }
        }};
        ($event:expr, $data:expr, $binding:expr) => {{
            if let Err(e) = clients::append_chrono(http, &chrono_url, &tid, $event, $data, $binding).await {
                tracing::warn!(error = %e, event = $event, "chrono append failed (non-fatal)");
            }
        }};
    }

    macro_rules! on_error {
        ($err:expr, $step:literal) => {{
            let err: GatewayError = $err;
            let _ = tokio::time::timeout(
                Duration::from_secs(5),
                clients::append_chrono(
                    http,
                    &chrono_url,
                    &tid,
                    "pipeline_error",
                    serde_json::json!({"step": $step, "error": err.to_string()}),
                    None,
                ),
            )
            .await;
            return Err(err);
        }};
    }

    // ── Step 5: PCE + PRISM + NECA — run in parallel ─────────────────────────
    //
    // PATENT NOTE (PCE-NM-1): The three content analysis services run concurrently
    // after AIP verification. This is load-bearing: sequential execution would add
    // hundreds of milliseconds of unnecessary latency. PCE and NECA results are
    // soft dependencies — if either service is unavailable, the pipeline continues
    // with degraded provenance/entropy data and CCVL uses only PRISM.

    // Extract raw_text for PCE watermark detection and NECA entropy analysis.
    // This is safe because the gateway has already validated content_type.
    let raw_text_opt: Option<String> = if content_type == "text" {
        String::from_utf8(content.clone()).ok()
    } else {
        None
    };

    let source_type_value = pce_metadata
        .source_url
        .clone()
        .map(|_| "url".to_owned())
        .unwrap_or_else(|| content_type.clone());
    let pce_signature_present = pce_metadata.signature.as_ref().is_some();
    let pce_timestamp_present = pce_metadata.claimed_timestamp.as_ref().is_some()
        || pce_metadata.exif_timestamp.as_ref().is_some();

    let pce_req = PceEvaluateRequest {
        request_id: request_id.clone(),
        content_hash: content_hash.clone(),
        content_type: content_type.clone(),
        metadata: pce_metadata, // Phase 16: real metadata from multipart form
        raw_text: raw_text_opt.clone(),
    };

    let neca_req = NecaAnalyzeRequest {
        request_id: request_id.clone(),
        content_type: content_type.clone(),
        content_hash: content_hash.clone(),
        raw_text: raw_text_opt,
    };

    let (prism_result, pce_result, neca_result) = tokio::join!(
        with_timeout(
            clients::detect_prism(
                http,
                &state.config.prism_url,
                content.clone(),
                &content_type,
                &trace_id
            ),
            timeout,
            "prism",
        ),
        with_timeout(
            clients::evaluate_pce(http, &state.config.pce_url, pce_req),
            timeout,
            "pce",
        ),
        with_timeout(
            clients::analyze_neca(http, &state.config.neca_url, neca_req),
            timeout,
            "neca",
        ),
    );

    let prism_resp = match prism_result {
        Ok(r) => r,
        Err(e) => on_error!(e, "prism_detect"),
    };

    // PCE and NECA are soft dependencies — log failures but continue.
    let pce_resp = match pce_result {
        Ok(r) => {
            tracing::debug!(
                request_id = %request_id,
                provenance_score = r.provenance_score,
                "pce complete"
            );
            Some(r)
        }
        Err(e) => {
            tracing::warn!(error = %e, "pce unavailable — continuing without provenance signals");
            None
        }
    };

    let neca_resp = match neca_result {
        Ok(r) => {
            tracing::debug!(
                request_id = %request_id,
                neca_ai_score = r.neca_ai_score,
                "neca complete"
            );
            Some(r)
        }
        Err(e) => {
            tracing::warn!(error = %e, "neca unavailable — continuing without entropy signals");
            None
        }
    };

    if prism_resp.content_hash != content_hash && !prism_resp.content_hash.is_empty() {
        tracing::warn!(
            gateway_hash = %content_hash,
            prism_hash   = %prism_resp.content_hash,
            "content hash mismatch between gateway and PRISM"
        );
    }

    // ── Step 6: Append parallel_complete ──────────────────────────────────────
    append_or_log!(
        "parallel_complete",
        serde_json::json!({
            "prism_score":       prism_resp.prism_score,
            "content_hash":      prism_resp.content_hash,
            "model_backend":     prism_resp.model_backend,
            "processing_ms":     prism_resp.processing_ms,
            "pce_score":         pce_resp.as_ref().map(|r| r.provenance_score),
            "pce_available":     pce_resp.is_some(),
            "neca_ai_score":     neca_resp.as_ref().map(|r| r.neca_ai_score),
            "neca_available":    neca_resp.is_some(),
        })
    );

    // ── Step 7: CCVL trust scoring — fuses PRISM + PCE + NECA ────────────────
    let ccvl_resp = match with_timeout(
        clients::score_ccvl(
            http,
            &state.config.ccvl_url,
            &request_id,
            prism_resp.prism_score,
            aip_resp.valid,
            &content_type,
            prism_resp.signals.clone(),
            pce_resp.as_ref().map(|r| r.provenance_score),
            pce_resp
                .as_ref()
                .map(|r| r.watermark_detected)
                .unwrap_or(false),
            pce_resp
                .as_ref()
                .map(|r| r.c2pa_ai_generation_present)
                .unwrap_or(false),
            pce_resp.as_ref().and_then(|r| r.temporal_consistent),
            neca_resp.as_ref().map(|r| r.neca_ai_score),
            // Phase 16: NECA sub-signals for CCVL echo-back
            neca_resp
                .as_ref()
                .and_then(|r| r.signals.as_ref())
                .map(|s| s.token_entropy),
            neca_resp
                .as_ref()
                .and_then(|r| r.signals.as_ref())
                .map(|s| s.free_energy),
        ),
        timeout,
        "ccvl",
    )
    .await
    {
        Ok(r) => r,
        Err(e) => on_error!(e, "ccvl_score"),
    };

    // Capture provenance_score before pce_resp is partially moved
    let provenance_score = pce_resp.as_ref().map(|r| r.provenance_score);

    // ── Step 8: Append ccvl_complete ──────────────────────────────────────────
    append_or_log!(
        "ccvl_complete",
        serde_json::json!({
            "ccvl_score":           ccvl_resp.ccvl_score,
            "prism_weight":         ccvl_resp.weight_breakdown.prism_weight,
            "identity_weight":      ccvl_resp.weight_breakdown.identity_weight,
            "content_type_penalty": ccvl_resp.weight_breakdown.content_type_penalty,
        })
    );

    // ── Step 9: VCP proof generation ─────────────────────────────────────────
    let prism_model_version = format!("prism-{}", prism_resp.model_backend);

    let vcp_resp = match with_timeout(
        clients::generate_vcp(
            http,
            &state.config.vcp_url,
            &request_id,
            &content_hash,
            prism_resp.prism_score,
            ccvl_resp.ccvl_score,
            &aip_token_jti,
            &prism_model_version,
            &evaluation_ts,
        ),
        timeout,
        "vcp",
    )
    .await
    {
        Ok(r) => r,
        Err(e) => on_error!(e, "vcp_generate"),
    };

    // ── Step 10: Append vcp_complete ──────────────────────────────────────────
    append_or_log!(
        "vcp_complete",
        serde_json::json!({
            "content_classification_hash": vcp_resp.content_classification_hash,
            "transaction_proof_hash":      vcp_resp.transaction_proof_hash,
            "canonical_input":             vcp_resp.canonical_input,
            "model_version":               vcp_resp.model_version,
        })
    );

    // ── Step 10.5: Compute canonical confidence ONCE (Phase 17 fix) ────────────
    // This is the SINGLE source of truth for confidence across Policy and EEE.
    // Eliminates the dual-computation bug (574 G1 violations in Phase 16).
    let neca_score_val = neca_resp.as_ref().map(|r| r.neca_ai_score);
    let canonical_conf = kairon_contracts::canonical_confidence(ccvl_resp.ccvl_score);

    // ── Step 11: Policy engine — apply rules in-process ───────────────────────
    let policy_in = PolicyInput {
        trust_score: ccvl_resp.ccvl_score,
        confidence: canonical_conf,
        pce_score: provenance_score,
        prism_score: prism_resp.prism_score,
        neca_score: neca_score_val,
        ccvl_verdict: ccvl_resp.verdict.clone(),
    };

    let policy_out = kairon_policy::apply_for_client(
        &policy_in,
        &state.policy_registry,
        client_id.as_deref(),
        policy_override.as_ref(),
    );

    // ── Step 12: EEE — produce decision basis and evidence in-process ─────────
    let prism_signals_in = prism_resp.signals.as_ref().map(|s| PrismSignalsIn {
        entropy_score: s.entropy_score,
        sentence_variance: s.sentence_variance,
        repetition_score: s.repetition_score,
        structure_score: s.structure_score,
    });

    let eee_in = EeeInput {
        trust_score: policy_out.trust_score,
        prism_score: prism_resp.prism_score,
        neca_score: neca_score_val,
        pce_score: provenance_score,
        signals: prism_signals_in.as_ref(),
        pce_c2pa_ai: pce_resp
            .as_ref()
            .map(|r| r.c2pa_ai_generation_present)
            .unwrap_or(false),
        pce_watermark: pce_resp
            .as_ref()
            .map(|r| r.watermark_detected)
            .unwrap_or(false),
        pce_temporal: pce_resp.as_ref().and_then(|r| r.temporal_consistent),
        content_type: &content_type,
        ccvl_verdict: &policy_out.verdict,
        risk_level: &ccvl_resp.risk_level,
        ccvl_score: ccvl_resp.ccvl_score,
        confidence: canonical_conf,
    };

    let eee_out = kairon_eee::explain(&eee_in, &policy_out.policies_applied);

    // ── Step 13: Compute final verdict ────────────────────────────────────────
    let trust_score = policy_out.trust_score;
    let verdict = if trust_score >= 0.70 {
        Verdict::Trusted
    } else if trust_score >= 0.40 {
        Verdict::Suspect
    } else {
        Verdict::Rejected
    };

    // ── Step 14: Append final verdict (chain anchor required) ─────────────────
    let verdict_append = match with_timeout(
        clients::append_chrono(
            http,
            &chrono_url,
            &tid,
            "verdict",
            serde_json::json!({
                "trust_score":                 trust_score,
                "verdict":                     format!("{verdict:?}"),
                "risk_verdict":                policy_out.verdict.clone(),
                "risk_level":                  eee_out.risk_level.clone(),
                "decision_basis":              eee_out.decision_basis.clone(),
                "confidence":                  eee_out.confidence,
                "policies_applied":            policy_out.policies_applied.clone(),
                "content_classification_hash": vcp_resp.content_classification_hash.clone(),
                "transaction_proof_hash":      vcp_resp.transaction_proof_hash.clone(),
                "latency_ms":                  t0.elapsed().as_millis() as u64,
            }),
            delegation_binding.clone(),
        ),
        timeout,
        "chrono",
    )
    .await
    {
        Ok(v) => v,
        Err(e) => on_error!(e, "chrono_verdict_append"),
    };

    let evaluated_at = verdict_append.appended_at.clone();
    let latency_ms = t0.elapsed().as_millis() as u64;

    tracing::info!(
        request_id  = %request_id,
        trace_id    = %trace_id,
        trust_score,
        verdict     = ?verdict,
        risk_verdict = %policy_out.verdict,
        risk_level   = %eee_out.risk_level,
        latency_ms,
        "pipeline complete"
    );

    // ── Step 15: Return TrustResponse + optional KTS v1 payload ───────────────
    let risk_signals = prism_resp.signals.as_ref().map(|s| RiskSignals {
        entropy_score: s.entropy_score,
        sentence_variance: s.sentence_variance,
        repetition_score: s.repetition_score,
        structure_score: s.structure_score,
    });

    let evidence_block = EvidenceBlock {
        provenance: eee_out.evidence.provenance.clone(),
        entropy: eee_out.evidence.entropy.clone(),
        statistical: eee_out.evidence.statistical.clone(),
        consensus: eee_out.evidence.consensus.clone(),
    };

    let decision_basis = eee_out.decision_basis.clone();
    let explainability_trace = eee_out.explainability_trace.clone();
    let response_mode = if legacy_mode && !kts_mode {
        "legacy".to_owned()
    } else if legacy_mode && kts_mode {
        "hybrid".to_owned()
    } else {
        "kts".to_owned()
    };

    let kts_payload = if legacy_mode && !kts_mode {
        None
    } else {
        let kts_decision = KtsDecision {
            trust_score,
            verdict: kts::parse_kts_verdict(&policy_out.verdict),
            confidence: eee_out.confidence,
            risk_level: eee_out.risk_level.clone(),
        };
        let kts_explainability = KtsExplainability {
            decision_basis: decision_basis.clone(),
            evidence_block: KtsEvidenceBlock {
                provenance: evidence_block.provenance.clone(),
                entropy: evidence_block.entropy.clone(),
                statistical: evidence_block.statistical.clone(),
                consensus: evidence_block.consensus.clone(),
            },
            signals: KtsSignalBlock {
                prism_score: prism_resp.prism_score,
                neca_score: neca_score_val,
                provenance_score,
                entropy_score: prism_resp.signals.as_ref().map(|s| s.entropy_score),
                repetition_score: prism_resp.signals.as_ref().map(|s| s.repetition_score),
                structure_score: prism_resp.signals.as_ref().map(|s| s.structure_score),
            },
        };
        let kts_provenance = KtsProvenance {
            source_type: source_type_value.clone(),
            metadata_score: provenance_score.unwrap_or(0.5),
            flags: KtsProvenanceFlags {
                c2pa: pce_resp
                    .as_ref()
                    .map(|r| r.c2pa_ai_generation_present || r.c2pa_valid.unwrap_or(false))
                    .unwrap_or(false),
                signature: pce_signature_present
                    || pce_resp
                        .as_ref()
                        .and_then(|r| r.signature_valid)
                        .unwrap_or(false),
                timestamp: pce_timestamp_present
                    || pce_resp
                        .as_ref()
                        .and_then(|r| r.temporal_consistent)
                        .is_some(),
            },
        };
        let kts_identity = KtsIdentity {
            issuer: aip_resp.agent_id.clone(),
            delegation_chain: delegation_binding
                .as_ref()
                .map(|d| vec![d.delegation_id.clone(), d.delegatee_id.clone()])
                .unwrap_or_default(),
            token_fingerprint: kts::token_fingerprint(&agent_token),
        };
        let kts_audit = KtsAudit {
            trace_id: trace_id.clone(),
            timestamp: evaluated_at.clone(),
            chain_position: verdict_append.sequence,
            entry_hash: verdict_append.entry_hash.clone(),
            audit_log_ref: Some(format!("{}/v1/trace/{}", state.config.chrono_url, trace_id)),
        };

        let decision_hash = kts::compute_decision_hash(
            &kts_decision,
            &kts_explainability,
            &kts_provenance,
            &kts_identity,
        );
        let proof_hash = kts::compute_proof_hash(&content_hash, &decision_hash, &kts_audit);
        let sig_payload = kts::signature_payload(
            "KTS/v1",
            &content_hash,
            &decision_hash,
            &proof_hash,
            &trace_id,
            verdict_append.sequence,
        );
        let signature = state.kts_signing_key.sign_b64(&sig_payload);

        Some(KtsResponseV1 {
            version: "KTS/v1".to_owned(),
            decision: kts_decision,
            explainability: kts_explainability,
            provenance: kts_provenance,
            identity: kts_identity,
            proof: KtsProof {
                content_hash: content_hash.clone(),
                decision_hash,
                proof_hash,
                signature,
                public_key: state.kts_signing_key.public_key_b64.clone(),
                key_fingerprint: state.kts_signing_key.key_fingerprint.clone(),
            },
            audit: kts_audit,
            policy: KtsPolicy {
                policies_applied: policy_out.policies_applied.clone(),
                safety_bias_triggered: policy_out.safety_bias_triggered,
                override_reason: policy_out.override_reason.clone(),
            },
        })
    };

    let response = TrustResponse {
        request_id,
        trust_score,
        verdict,
        components: ComponentScores {
            prism_score: prism_resp.prism_score,
            aip_verified: aip_resp.valid,
            ccvl_score: ccvl_resp.ccvl_score,
            vcp_content_hash: vcp_resp.content_classification_hash.clone(),
            vcp_transaction_hash: vcp_resp.transaction_proof_hash.clone(),
        },
        trace_id: trace_id.clone(),
        transaction_proof_hash: vcp_resp.transaction_proof_hash.clone(),
        content_classification_hash: vcp_resp.content_classification_hash,
        audit_log_ref: format!("{}/v1/trace/{}", state.config.chrono_url, trace_id),
        evaluated_at,
        latency_ms,
        risk_verdict: Some(policy_out.verdict),
        confidence: Some(eee_out.confidence),
        risk_level: Some(eee_out.risk_level),
        explanation: Some(ccvl_resp.explanation),
        signals: risk_signals,
        provenance_score,
        decision_basis: Some(decision_basis),
        evidence: Some(evidence_block),
        explainability_trace: Some(explainability_trace),
        score_signals: Some(ScoreSignals {
            prism_score: prism_resp.prism_score,
            neca_score: neca_score_val,
            provenance_score,
        }),
        proof: Some(ProofBlock {
            trace_id: trace_id.clone(),
            proof_hash: vcp_resp.transaction_proof_hash,
            reproducible: true,
        }),
        kts: kts_payload,
        response_mode: Some(response_mode),
    };

    if let Some(url) = webhook_url {
        let payload = serde_json::to_value(&response).unwrap_or_else(|_| serde_json::json!({}));
        let http_client = state.http.clone();
        let trace = trace_id.clone();
        let signing_secret = state.config.webhook_signing_secret.clone();
        let timeout_ms = state.config.webhook_timeout_ms;
        tokio::spawn(async move {
            dispatch_webhook(
                http_client,
                url,
                payload,
                trace,
                signing_secret,
                webhook_retries,
                timeout_ms,
            )
            .await;
        });
    }

    Ok(Json(response))
}

// ── GET /v1/audit/{trace_id} ──────────────────────────────────────────────────

pub async fn audit_get(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Response {
    proxy_chrono(&state.http, &state.config.chrono_url, &trace_id, "").await
}

// ── GET /v1/audit/{trace_id}/verify ───────────────────────────────────────────

pub async fn audit_verify(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Response {
    proxy_chrono(&state.http, &state.config.chrono_url, &trace_id, "/verify").await
}

// ── GET /v1/audit/{trace_id}/export ───────────────────────────────────────────

pub async fn audit_export(
    State(state): State<Arc<AppState>>,
    Path(trace_id): Path<String>,
) -> Response {
    proxy_chrono(&state.http, &state.config.chrono_url, &trace_id, "/export").await
}

/// Proxy a GET request to Chrono's /v1/trace/{trace_id}{suffix}.
/// Passes through the upstream status code and body bytes verbatim.
async fn proxy_chrono(
    client: &reqwest::Client,
    chrono_url: &str,
    trace_id: &str,
    suffix: &str,
) -> Response {
    let url = format!("{chrono_url}/v1/trace/{trace_id}{suffix}");

    match client.get(&url).send().await {
        Err(e) => {
            let body = Json(ErrorBody {
                error: format!("chrono unreachable: {e}"),
            });
            (StatusCode::BAD_GATEWAY, body).into_response()
        }
        Ok(upstream) => {
            let status = StatusCode::from_u16(upstream.status().as_u16())
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            let bytes = upstream.bytes().await.unwrap_or_default();

            let mut resp = (status, bytes).into_response();
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            resp
        }
    }
}
