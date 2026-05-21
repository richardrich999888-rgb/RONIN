//! kairon-beacon — Human Escalation Protocol (port :8096)

mod cascade;
mod channels;
mod context;
mod deadman;
mod escalation;
mod profile;
mod response;
mod types;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::channels::NotificationChannel;
use crate::escalation::EscalationStore;
use crate::types::*;

struct AppState {
    store: RwLock<EscalationStore>,
    total_count: AtomicU64,
    resolved_count: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-beacon".into(), version: env!("CARGO_PKG_VERSION").into() })
}

async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, active_escalations: s.store.read().await.active_count() })
}

async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!(
        "beacon_escalations_total {}\nbeacon_resolved_total {}\n",
        s.total_count.load(Ordering::Relaxed),
        s.resolved_count.load(Ordering::Relaxed),
    )
}

async fn create_escalation(
    State(s): State<Arc<AppState>>,
    Json(req): Json<EscalationRequest>,
) -> Json<serde_json::Value> {
    s.total_count.fetch_add(1, Ordering::Relaxed);
    let ctx = context::build_context_package(&req.agent_id, req.class, &req.trigger_reason, req.delegation_depth, 0, false, 0);
    let record = escalation::create_escalation(&req, ctx);
    let id = record.escalation_id.clone();
    channels::notify(&record, &[NotificationChannel::Log]);
    s.store.write().await.insert(record);
    Json(serde_json::json!({ "escalation_id": id, "status": "created" }))
}

async fn get_escalation(
    State(s): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<Json<EscalationRecord>, StatusCode> {
    s.store.read().await.get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn respond_escalation(
    State(s): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(resp): Json<HumanResponse>,
) -> (StatusCode, Json<serde_json::Value>) {
    match response::process_response(&resp) {
        Ok(new_status) => {
            let mut store = s.store.write().await;
            if let Some(r) = store.records.get_mut(&id) {
                r.status = new_status;
                s.resolved_count.fetch_add(1, Ordering::Relaxed);
                (StatusCode::OK, Json(serde_json::json!({ "status": "resolved" })))
            } else {
                (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "not found" })))
            }
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

async fn list_active(State(s): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let store = s.store.read().await;
    let ids: Vec<&str> = store.records.values()
        .filter(|r| r.status == EscalationStatus::Active)
        .map(|r| r.escalation_id.as_str()).collect();
    Json(serde_json::json!({ "active": ids, "count": ids.len() }))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState {
        store: RwLock::new(EscalationStore::new()),
        total_count: AtomicU64::new(0),
        resolved_count: AtomicU64::new(0),
    });
    let app = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/escalation", post(create_escalation))
        .route("/escalation/{id}", get(get_escalation))
        .route("/escalation/{id}/respond", post(respond_escalation))
        .route("/active", get(list_active))
        .with_state(state);
    let port: u16 = std::env::var("BEACON_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8096);
    let addr = format!("0.0.0.0:{port}");
    tracing::info!(addr = %addr, "Beacon listening");
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap_or_else(|e| panic!("{e}"));
    axum::serve(listener, app).await.expect("server error");
}
