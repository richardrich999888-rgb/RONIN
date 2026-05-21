//! Typed HTTP clients — one function per upstream service endpoint.
//!
//! Each function:
//!   1. Builds and sends the request
//!   2. Checks the HTTP status code
//!   3. Deserialises the typed response
//!   4. Returns a `ClientError` on any failure (network, non-2xx, parse error)
//!
//! Callers wrap every call with `tokio::time::timeout` — see handlers.rs.

use reqwest::Client;

use crate::models::{
    AipVerifyRequest, AipVerifyResponse, CcvlScoreRequest, CcvlScoreResponse, ChronoAppendRequest,
    ChronoAppendResponse, ChronoBeginRequest, ChronoBeginResponse, DelegationBinding,
    NecaAnalyzeRequest, NecaAnalyzeResponse, PceEvaluateRequest, PceEvaluateResponse,
    PrismDetectResponse, PrismSignals, VcpGenerateRequest, VcpGenerateResponse,
};

// ── Error type ────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct ClientError {
    pub service: &'static str,
    pub message: String,
}

impl ClientError {
    pub fn new(service: &'static str, msg: impl Into<String>) -> Self {
        Self {
            service,
            message: msg.into(),
        }
    }
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.service, self.message)
    }
}

// ── Shared helper ─────────────────────────────────────────────────────────────

async fn check_and_parse<T: serde::de::DeserializeOwned>(
    service: &'static str,
    resp: reqwest::Response,
) -> Result<T, ClientError> {
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(ClientError::new(service, format!("HTTP {status}: {body}")));
    }
    resp.json::<T>()
        .await
        .map_err(|e| ClientError::new(service, format!("response parse error: {e}")))
}

// ── AIP: POST /v1/identity/verify ─────────────────────────────────────────────

pub async fn verify_aip(
    client: &Client,
    aip_url: &str,
    token: &str,
) -> Result<AipVerifyResponse, ClientError> {
    let url = format!("{aip_url}/v1/identity/verify");
    let body = AipVerifyRequest {
        token: token.to_owned(),
    };

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("aip", format!("connection error: {e}")))?;

    check_and_parse("aip", resp).await
}

// ── PRISM: POST /v1/detect (multipart) ────────────────────────────────────────

/// Map the gateway's logical content_type to the MIME type sent to PRISM.
/// PRISM classifies based on MIME type, so this determines which handler runs.
fn content_type_to_mime(content_type: &str) -> &'static str {
    match content_type {
        "image" => "image/jpeg",
        "video" => "video/mp4",
        "audio" => "audio/mpeg",
        _ => "text/plain", // "text" and unknown
    }
}

pub async fn detect_prism(
    client: &Client,
    prism_url: &str,
    content: Vec<u8>,
    content_type: &str,
    trace_id: &str,
) -> Result<PrismDetectResponse, ClientError> {
    let url = format!("{prism_url}/v1/detect");
    let mime = content_type_to_mime(content_type);

    let file_part = reqwest::multipart::Part::bytes(content)
        .mime_str(mime)
        .map_err(|e| ClientError::new("prism", format!("invalid MIME type: {e}")))?
        .file_name("content");

    let form = reqwest::multipart::Form::new()
        .part("file", file_part)
        .text("trace_id", trace_id.to_owned());

    let resp = client
        .post(&url)
        .multipart(form)
        .send()
        .await
        .map_err(|e| ClientError::new("prism", format!("connection error: {e}")))?;

    check_and_parse("prism", resp).await
}

// ── PCE: POST /v1/provenance/evaluate ─────────────────────────────────────────

/// Evaluates content provenance via the PCE service.
///
/// Runs concurrently with PRISM and NECA after AIP verification.
/// PCE degrades gracefully — if unavailable, the pipeline continues
/// with provenance_score=None (neutral contribution to CCVL).
pub async fn evaluate_pce(
    client: &Client,
    pce_url: &str,
    body: PceEvaluateRequest,
) -> Result<PceEvaluateResponse, ClientError> {
    let url = format!("{pce_url}/v1/provenance/evaluate");

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("pce", format!("connection error: {e}")))?;

    check_and_parse("pce", resp).await
}

// ── NECA: POST /v1/entropy/analyze ────────────────────────────────────────────

/// Analyzes content entropy via the NECA service.
///
/// Runs concurrently with PRISM and PCE after AIP verification.
/// NECA returns content_type_supported=false for non-text content.
/// If unavailable, the pipeline continues with neca_ai_score=None.
pub async fn analyze_neca(
    client: &Client,
    neca_url: &str,
    body: NecaAnalyzeRequest,
) -> Result<NecaAnalyzeResponse, ClientError> {
    let url = format!("{neca_url}/v1/entropy/analyze");

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("neca", format!("connection error: {e}")))?;

    check_and_parse("neca", resp).await
}

// ── CCVL: POST /v1/score ──────────────────────────────────────────────────────

/// Forwards PRISM, PCE, and NECA outputs to CCVL for weighted fusion.
#[allow(clippy::too_many_arguments)]
pub async fn score_ccvl(
    client: &Client,
    ccvl_url: &str,
    request_id: &str,
    prism_score: f64,
    aip_verified: bool,
    content_type: &str,
    signals: Option<PrismSignals>,
    pce_provenance_score: Option<f64>,
    pce_watermark_detected: bool,
    pce_c2pa_ai_generation: bool,
    pce_temporal_consistent: Option<bool>,
    neca_ai_score: Option<f64>,
    neca_token_entropy: Option<f64>,
    neca_free_energy: Option<f64>,
) -> Result<CcvlScoreResponse, ClientError> {
    let url = format!("{ccvl_url}/v1/score");
    let body = CcvlScoreRequest {
        request_id: request_id.to_owned(),
        prism_score,
        aip_verified,
        content_type: content_type.to_owned(),
        signals,
        pce_provenance_score,
        pce_watermark_detected,
        pce_c2pa_ai_generation,
        pce_temporal_consistent,
        neca_ai_score,
        neca_token_entropy,
        neca_free_energy,
    };

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("ccvl", format!("connection error: {e}")))?;

    check_and_parse("ccvl", resp).await
}

// ── VCP: POST /v1/proof/generate ─────────────────────────────────────────────

pub async fn generate_vcp(
    client: &Client,
    vcp_url: &str,
    request_id: &str,
    content_hash: &str,
    prism_score: f64,
    ccvl_score: f64,
    aip_token_jti: &str,
    prism_model_version: &str,
    timestamp: &str,
) -> Result<VcpGenerateResponse, ClientError> {
    let url = format!("{vcp_url}/v1/proof/generate");
    let body = VcpGenerateRequest {
        request_id: request_id.to_owned(),
        content_hash: content_hash.to_owned(),
        prism_score,
        ccvl_score,
        aip_token_jti: aip_token_jti.to_owned(),
        prism_model_version: prism_model_version.to_owned(),
        timestamp: timestamp.to_owned(),
    };

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("vcp", format!("connection error: {e}")))?;

    check_and_parse("vcp", resp).await
}

// ── Chrono: POST /v1/trace/begin ─────────────────────────────────────────────

pub async fn begin_chrono(
    client: &Client,
    chrono_url: &str,
    trace_id: &str,
    metadata: serde_json::Value,
) -> Result<ChronoBeginResponse, ClientError> {
    let url = format!("{chrono_url}/v1/trace/begin");
    let body = ChronoBeginRequest {
        trace_id: trace_id.to_owned(),
        metadata: Some(metadata),
    };

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("chrono", format!("connection error: {e}")))?;

    check_and_parse("chrono", resp).await
}

// ── Chrono: POST /v1/trace/append ────────────────────────────────────────────

pub async fn append_chrono(
    client: &Client,
    chrono_url: &str,
    trace_id: &str,
    event: &str,
    data: serde_json::Value,
    delegation_binding: Option<DelegationBinding>,
) -> Result<ChronoAppendResponse, ClientError> {
    let url = format!("{chrono_url}/v1/trace/append");
    let body = ChronoAppendRequest {
        trace_id: trace_id.to_owned(),
        event: event.to_owned(),
        data,
        delegation_binding,
    };

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| ClientError::new("chrono", format!("connection error: {e}")))?;

    check_and_parse("chrono", resp).await
}
