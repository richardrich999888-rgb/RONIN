//! kairon-lineage — Training Provenance Attestation (port :8098)

mod attestation;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::types::*;

struct AppState { attestations: RwLock<HashMap<String, TrainingAttestation>>, total: AtomicU64 }

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-lineage".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, attestations: s.attestations.read().await.len() })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("lineage_attestations_total {}\n", s.total.load(Ordering::Relaxed))
}

async fn attest(State(s): State<Arc<AppState>>, Json(req): Json<AttestRequest>) -> Json<serde_json::Value> {
    s.total.fetch_add(1, Ordering::Relaxed);
    let att = attestation::create_attestation(&req);
    let id = att.attestation_id.clone();
    let chain_hash = att.chain_hash.clone();
    s.attestations.write().await.insert(id.clone(), att);
    Json(serde_json::json!({ "attestation_id": id, "chain_hash": chain_hash }))
}

async fn get_attestation(State(s): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<TrainingAttestation>, StatusCode> {
    s.attestations.read().await.get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState { attestations: RwLock::new(HashMap::new()), total: AtomicU64::new(0) });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/attest", post(attest))
        .route("/attestation/{id}", get(get_attestation))
        .with_state(state);
    let port: u16 = std::env::var("LINEAGE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8098);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Lineage listening");
    axum::serve(listener, app).await.expect("server error");
}
