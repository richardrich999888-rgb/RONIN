//! KAIRON inter-service request signing.
//!
//! All requests from the gateway to internal services must carry these headers:
//!
//!   X-Kairon-Service:    "gateway"
//!   X-Kairon-Timestamp:  Unix timestamp in milliseconds (string)
//!   X-Kairon-Request-Id: UUID v4 (unique per request)
//!   X-Kairon-Sig:        HMAC-SHA256(secret, "<service>:<ts_ms>:<request_id>")
//!   X-Kairon-Trace-Id:   Pipeline trace identifier

use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

pub struct KaironHeaders {
    pub service: &'static str,
    pub timestamp: String,
    pub request_id: String,
    pub sig: String,
    pub trace_id: String,
}

/// Generate a complete set of signed headers for an outbound request.
pub fn make_headers(secret: &str, trace_id: &str) -> KaironHeaders {
    let ts_ms = now_ms();
    let request_id = Uuid::new_v4().to_string();

    let msg = format!("gateway:{}:{}", ts_ms, request_id);
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .expect("HMAC accepts keys of any length");
    mac.update(msg.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());

    KaironHeaders {
        service: "gateway",
        timestamp: ts_ms.to_string(),
        request_id,
        sig,
        trace_id: trace_id.to_string(),
    }
}
