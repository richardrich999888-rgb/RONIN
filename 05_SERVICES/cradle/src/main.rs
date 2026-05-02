//! kairon-cradle — Agent Lifecycle Governance (port :8097)

mod lifecycle;
mod types;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}, Json, Router};
use crate::types::*;

struct AppState { agents: RwLock<HashMap<String, AgentRecord>>, transitions: AtomicU64 }

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".into(), service: "kairon-cradle".into(), version: env!("CARGO_PKG_VERSION").into() })
}
async fn ready(State(s): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse { ready: true, agents_managed: s.agents.read().await.len() })
}
async fn metrics(State(s): State<Arc<AppState>>) -> String {
    format!("cradle_transitions_total {}\ncradle_agents {}\n", s.transitions.load(Ordering::Relaxed), s.agents.read().await.len())
}

async fn register_agent(State(s): State<Arc<AppState>>, Json(body): Json<serde_json::Value>) -> (StatusCode, Json<serde_json::Value>) {
    let id = body["agent_id"].as_str().unwrap_or("unknown").to_owned();
    let creator = body["creator"].as_str().unwrap_or("").to_owned();
    let caps: Vec<String> = body["capabilities"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
    let record = lifecycle::register(&id, &creator, caps);
    s.agents.write().await.insert(id.clone(), record);
    (StatusCode::CREATED, Json(serde_json::json!({ "agent_id": id, "state": "Registered" })))
}

async fn get_agent(State(s): State<Arc<AppState>>, Path(id): Path<String>) -> Result<Json<AgentRecord>, StatusCode> {
    s.agents.read().await.get(&id).cloned().map(Json).ok_or(StatusCode::NOT_FOUND)
}

async fn transition(State(s): State<Arc<AppState>>, Json(req): Json<TransitionRequest>) -> (StatusCode, Json<serde_json::Value>) {
    s.transitions.fetch_add(1, Ordering::Relaxed);
    let mut agents = s.agents.write().await;
    match agents.get_mut(&req.agent_id) {
        Some(record) => match lifecycle::transition(record, &req) {
            Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "state": record.state.as_str() }))),
            Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
        },
        None => (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "agent not found" }))),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().json().with_env_filter(
        tracing_subscriber::EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
    ).init();
    let state = Arc::new(AppState { agents: RwLock::new(HashMap::new()), transitions: AtomicU64::new(0) });
    let app = Router::new()
        .route("/health", get(health)).route("/ready", get(ready)).route("/metrics", get(metrics))
        .route("/agent", post(register_agent))
        .route("/agent/{id}", get(get_agent))
        .route("/agent/transition", post(transition))
        .with_state(state);
    let port: u16 = std::env::var("CRADLE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8097);
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await.unwrap_or_else(|e| panic!("{e}"));
    tracing::info!(port, "Cradle listening");
    axum::serve(listener, app).await.expect("server error");
}
