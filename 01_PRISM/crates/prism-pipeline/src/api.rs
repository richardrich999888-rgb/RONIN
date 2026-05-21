//! Phase 8 — Minimal API Server.
//!
//! Simple HTTP server using `tiny_http` with JSON endpoints
//! for content verification and attestation.

use crate::attestation;
use crate::ingest;
use crate::pipeline::{self, PipelineConfig};

/// Run the API server on the given port.
///
/// Endpoints:
/// - `POST /verify` — Verify content (body = raw bytes)
/// - `POST /attest` — Generate attestation (body = raw bytes)
/// - `GET /health` — Health check
pub fn run_server(port: u16) {
    let addr = format!("0.0.0.0:{}", port);
    let server = match tiny_http::Server::http(&addr) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to start server on {}: {}", addr, e);
            return;
        }
    };

    eprintln!("PRISM API listening on http://{}", addr);
    eprintln!("  POST /verify  — Verify content");
    eprintln!("  POST /attest  — Generate attestation");
    eprintln!("  GET  /health  — Health check");

    for mut request in server.incoming_requests() {
        let url = request.url().to_string();
        let method = request.method().to_string();

        match (method.as_str(), url.as_str()) {
            ("GET", "/health") => {
                let resp = json_response(200, r#"{"status":"healthy","version":"0.1.0"}"#);
                let _ = request.respond(resp);
            }
            ("POST", "/verify") => {
                let resp = handle_verify(&mut request);
                let _ = request.respond(resp);
            }
            ("POST", "/attest") => {
                let resp = handle_attest(&mut request);
                let _ = request.respond(resp);
            }
            _ => {
                let resp = json_response(
                    404,
                    r#"{"error":"Not found","endpoints":["/verify","/attest","/health"]}"#,
                );
                let _ = request.respond(resp);
            }
        }
    }
}

fn handle_verify(
    request: &mut tiny_http::Request,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let mut body = Vec::new();
    if let Err(e) = request.as_reader().read_to_end(&mut body) {
        return json_response(400, &format!(r#"{{"error":"Read error: {}"}}"#, e));
    }

    if body.is_empty() {
        return json_response(400, r#"{"error":"Empty body"}"#);
    }

    let content = match ingest::ingest_bytes(body, prism_types::content::ContentType::Unknown) {
        Ok(c) => c,
        Err(e) => return json_response(400, &format!(r#"{{"error":"{}"}}"#, e)),
    };

    let config = PipelineConfig::default();
    match pipeline::verify_content(&content, &config) {
        Ok(result) => {
            let flags: Vec<String> = result.anomaly_flags.iter().map(|f| f.to_string()).collect();
            let json = format!(
                r#"{{"valid":{},"content_hash":"{}","content_size":{},"entropy_score":{:.4},"anomaly_score":{:.4},"classification":"{:?}","anomaly_flags":[{}],"quorum_met":{},"signature_count":{},"validator_count":{}}}"#,
                result.valid,
                hex_encode(&result.content_hash),
                result.content_size,
                result.entropy_score,
                result.anomaly_score,
                result.classification,
                flags.iter().map(|f| format!("\"{}\"", f)).collect::<Vec<_>>().join(","),
                result.quorum_met,
                result.signature_count,
                result.validator_count,
            );
            json_response(200, &json)
        }
        Err(e) => json_response(500, &format!(r#"{{"error":"{}"}}"#, e)),
    }
}

fn handle_attest(
    request: &mut tiny_http::Request,
) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let mut body = Vec::new();
    if let Err(e) = request.as_reader().read_to_end(&mut body) {
        return json_response(400, &format!(r#"{{"error":"Read error: {}"}}"#, e));
    }

    if body.is_empty() {
        return json_response(400, r#"{"error":"Empty body"}"#);
    }

    let content = match ingest::ingest_bytes(body, prism_types::content::ContentType::Unknown) {
        Ok(c) => c,
        Err(e) => return json_response(400, &format!(r#"{{"error":"{}"}}"#, e)),
    };

    match attestation::create_attestation(&content) {
        Ok(att) => {
            let json = format!(
                r#"{{"content_hash":"{}","entropy_score":{:.4},"generator_id":"{}","public_key_bytes":{},"signature_bytes":{},"cpc_version":{}}}"#,
                hex_encode(&content.content_hash),
                att.entropy_score,
                hex_encode(att.generator_id.as_bytes()),
                att.public_key_bytes.len(),
                att.certificate.signature.0.len(),
                att.certificate.version,
            );
            json_response(200, &json)
        }
        Err(e) => json_response(500, &format!(r#"{{"error":"{}"}}"#, e)),
    }
}

fn json_response(status: u16, body: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    let data = body.as_bytes().to_vec();
    let header =
        tiny_http::Header::from_bytes("Content-Type", "application/json").unwrap();

    tiny_http::Response::new(
        tiny_http::StatusCode(status),
        vec![header],
        std::io::Cursor::new(data.clone()),
        Some(data.len()),
        None,
    )
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}
