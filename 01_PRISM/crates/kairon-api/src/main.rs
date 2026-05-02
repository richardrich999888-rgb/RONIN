use axum::{
    routing::{post, get},
    Router, Json, http::StatusCode, response::IntoResponse,
};
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;

mod types;
mod pipeline;

use types::{VerifyRequest, VerifyResponse};
use pipeline::TrustPipeline;

// Shared application state
struct AppState {
    pipeline: TrustPipeline,
}

#[tokio::main]
async fn main() {
    let state = Arc::new(AppState {
        pipeline: TrustPipeline::new(),
    });

    let app = Router::new()
        .route("/health", get(|| async { "KAIRON API OK" }))
        .route("/trust/verify", post(verify_handler))
        .with_state(state);

    let port = 8080;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("🚀 KAIRON Unified Trust API running at http://localhost:{}", port);
    println!("📡 Endpoint: POST /trust/verify");
    
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn verify_handler(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    Json(payload): Json<VerifyRequest>,
) -> impl IntoResponse {
    println!("⚡ Received verification request from Agent: {}", payload.metadata.agent_id);
    
    // Process payload through the unified pipeline
    let response: VerifyResponse = state.pipeline.verify(payload);
    
    let status_code = match response.risk_level.as_str() {
        "critical" => StatusCode::FORBIDDEN,
        _ => StatusCode::OK,
    };

    (status_code, Json(response))
}
