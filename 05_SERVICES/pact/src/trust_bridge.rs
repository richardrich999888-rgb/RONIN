use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use crate::types::{CapabilitySet, TrustBridge};

fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

/// Create an ephemeral cross-domain trust bridge.
/// Granted scope is always the INTERSECTION of both domains' capabilities (not union).
pub fn create_bridge(domain_a: &str, domain_b: &str, caps_a: &CapabilitySet, caps_b: &CapabilitySet, ttl_secs: u64) -> TrustBridge {
    TrustBridge {
        bridge_id: format!("bridge_{}", &Uuid::new_v4().to_string().replace('-', "")[..12]),
        domain_a: domain_a.to_owned(),
        domain_b: domain_b.to_owned(),
        granted_scope: caps_a.intersect(caps_b),
        ttl_secs,
        created_at_ms: now_ms(),
    }
}

pub fn is_expired(bridge: &TrustBridge) -> bool {
    let now = now_ms();
    now > bridge.created_at_ms + bridge.ttl_secs * 1000
}
