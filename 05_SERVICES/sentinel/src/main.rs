//! kairon-sentinel — Runtime Behavior Enforcement (port :8090)
//!
//! Routes:
//!   POST /policy                → register PDL, returns bytecode hash
//!   GET  /policy/{hash}         → retrieve bytecode package info
//!   POST /agent/{id}/evaluate   → evaluate an agent action
//!   GET  /agent/{id}/status     → enforcement status
//!   POST /agent/{id}/kill       → administrative kill
//!   POST /agent/{id}/release    → release killed agent
//!   GET  /health
//!   GET  /ready
//!   GET  /metrics

pub mod behavior;
pub mod checkpoint;
pub mod compiler;
pub mod kill_switch;
pub mod pdl;
pub mod sar;
pub mod types;
pub mod vm;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};

use crate::compiler::BytecodePackage;
use crate::sar::AgentRegistry;
use crate::types::*;

pub struct AppState {
    policy_store: RwLock<HashMap<String, BytecodePackage>>,
    registry: AgentRegistry,
    eval_count: AtomicU64,
    deny_count: AtomicU64,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_owned(),
        service: "kairon-sentinel".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    })
}

async fn ready(State(state): State<Arc<AppState>>) -> Json<ReadyResponse> {
    Json(ReadyResponse {
        ready: true,
        agents_monitored: state.registry.agent_count().await,
    })
}

async fn metrics(State(state): State<Arc<AppState>>) -> String {
    format!(
        "# HELP sentinel_eval_total Total policy evaluations\n\
         sentinel_eval_total {}\n\
         # HELP sentinel_deny_total Total denied actions\n\
         sentinel_deny_total {}\n\
         # HELP sentinel_agents Monitored agents\n\
         sentinel_agents {}\n",
        state.eval_count.load(Ordering::Relaxed),
        state.deny_count.load(Ordering::Relaxed),
        state.registry.agent_count().await,
    )
}

async fn register_policy(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PolicyRegistration>,
) -> Result<Json<PolicyRegistrationResponse>, (StatusCode, String)> {
    let doc = pdl::parse(&req.pdl_source).map_err(|e| (StatusCode::BAD_REQUEST, e))?;
    let bytecode = compiler::compile(&doc);
    let hash = bytecode.policy_hash.clone();
    let len = bytecode.instructions.len();
    state.policy_store.write().await.insert(hash.clone(), bytecode);
    Ok(Json(PolicyRegistrationResponse {
        policy_hash: hash,
        bytecode_len: len,
    }))
}

async fn get_policy(
    State(state): State<Arc<AppState>>,
    Path(hash): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let store = state.policy_store.read().await;
    match store.get(&hash) {
        Some(bc) => Ok(Json(serde_json::json!({
            "policy_hash": bc.policy_hash,
            "instruction_count": bc.instructions.len(),
        }))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

async fn evaluate_action(
    State(state): State<Arc<AppState>>,
    Json(req): Json<EvaluateRequest>,
) -> Json<EvaluateResponse> {
    state.eval_count.fetch_add(1, Ordering::Relaxed);
    let start = std::time::Instant::now();

    let (verdict, reason) = sar::evaluate_action(&state.registry, &req.action, None).await;

    if verdict == EnforcementVerdict::Deny {
        state.deny_count.fetch_add(1, Ordering::Relaxed);
    }

    Json(EvaluateResponse {
        verdict,
        reason,
        eval_us: start.elapsed().as_micros() as u64,
    })
}

async fn get_agent_status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<AgentStatusResponse> {
    let agent = state.registry.get_or_create(&id).await;
    let s = agent.read().await;
    let embedding_hash = hex::encode(s.behavior.state_hash());
    Json(AgentStatusResponse {
        agent_id: id,
        is_alive: s.kill_switch.is_alive(),
        policy_hash: s.bytecode.as_ref().map(|b| b.policy_hash.clone()),
        violation_count: s.violation_count,
        behavioral_state_hash: embedding_hash,
    })
}

async fn kill_agent(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(_req): Json<KillRequest>,
) -> StatusCode {
    let agent = state.registry.get_or_create(&id).await;
    agent.read().await.kill_switch.kill();
    tracing::warn!(agent_id = %id, "agent killed");
    StatusCode::OK
}

async fn release_agent(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> StatusCode {
    let agent = state.registry.get_or_create(&id).await;
    agent.read().await.kill_switch.release();
    tracing::info!(agent_id = %id, "agent released");
    StatusCode::OK
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let state = Arc::new(AppState {
        policy_store: RwLock::new(HashMap::new()),
        registry: AgentRegistry::new(),
        eval_count: AtomicU64::new(0),
        deny_count: AtomicU64::new(0),
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready))
        .route("/metrics", get(metrics))
        .route("/policy", post(register_policy))
        .route("/policy/{hash}", get(get_policy))
        .route("/agent/{id}/evaluate", post(evaluate_action))
        .route("/agent/{id}/status", get(get_agent_status))
        .route("/agent/{id}/kill", post(kill_agent))
        .route("/agent/{id}/release", post(release_agent))
        .with_state(state);

    let port: u16 = std::env::var("SENTINEL_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8090);

    let addr = format!("0.0.0.0:{port}");
    tracing::info!(addr = %addr, "Sentinel listening");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| panic!("bind {addr}: {e}"));
    axum::serve(listener, app).await.expect("server error");
}
