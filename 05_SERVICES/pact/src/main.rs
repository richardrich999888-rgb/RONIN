//! kairon-pact — Inter-Agent Negotiation (port :8091)

mod negotiation;
mod trust_bridge;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::types::*;

struct AppState {
    pacts: RwLock<HashMap<String, PactAgreement>>,
    total: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-pact".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, active_pacts: s.pacts.read().await.len() })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("pact_total {}\npact_active {}\n", s.total.load(Ordering::Relaxed), s.pacts.read().await.len())
}

async fn propose(State(s): State<Arc<AppState>>, Json(req): Json<NegotiationProposal>) -> Json<serde_json::Value> {
    s.total.fetch_add(1, Ordering::Relaxed);
    let pact = negotiation::propose(&req);
    let id = pact.pact_id.clone();
    s.pacts.write().await.insert(id.clone(), pact);
    Json(serde_json::json!({ "pact_id": id, "state": "Proposed" }))
}

async fn get_pact(State(s): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<PactAgreement>, StatusCode> {
    s.pacts.read().await.get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn accept_pact(
    State(s): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> (StatusCode, Json<serde_json::Value>) {
    let caps: Vec<String> = body["counterparty_capabilities"].as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_owned())).collect())
        .unwrap_or_default();
    let mut pacts = s.pacts.write().await;
    if let Some(pact) = pacts.get_mut(&id) {
        let proposal = NegotiationProposal {
            proposer_id: pact.party_a.clone(),
            counterparty_id: pact.party_b.clone(),
            proposed_capabilities: pact.agreed_capabilities.clone(),
            ttl_secs: pact.ttl_secs,
        };
        negotiation::accept(pact, &proposal, &caps);
        negotiation::bind(pact);
        (StatusCode::OK, Json(serde_json::json!({ "state": "Bound", "agreed_capabilities": pact.agreed_capabilities })))
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "not found" })))
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState { pacts: RwLock::new(HashMap::new()), total: AtomicU64::new(0) });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/negotiate/propose", post(propose))
        .route("/negotiate/{id}", get(get_pact))
        .route("/negotiate/{id}/accept", post(accept_pact))
        .with_state(state);
    let port: u16 = std::env::var("PACT_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8091);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Pact listening");
    axum::serve(listener, app).await.expect("server error");
}
