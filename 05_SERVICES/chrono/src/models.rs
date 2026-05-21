//! Chrono request / response types.

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── POST /v1/trace/begin ──────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct BeginRequest {
    /// Caller-supplied trace ID (must be a UUID).
    pub trace_id: String,
    /// Free-form metadata attached to the trace (e.g. pipeline run ID, agent ID).
    pub metadata: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct BeginResponse {
    pub trace_id: String,
    pub started_at: String,
}

// ── DelegationBinding (NM-A4) ─────────────────────────────────────────────────

/// Binds a Chrono audit entry to a specific AIP delegation.
///
/// PATENT CLAIM (NM-A4): Including delegation_binding fields in the entry hash
/// ensures that any tampering with the authorization record breaks the chain.
/// An auditor can verify not only WHAT was logged but WHO was authorised to log it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DelegationBinding {
    /// The AIP delegation_id that authorised this audit entry.
    pub delegation_id: String,
    /// The agent ID (delegatee) that submitted this entry under the delegation.
    pub delegatee_id: String,
}

// ── POST /v1/trace/append ─────────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct AppendRequest {
    pub trace_id: String,
    /// Short event name, e.g. "prism_score", "aip_verified", "ccvl_score".
    pub event: String,
    /// Arbitrary JSON data associated with the event.
    pub data: Value,
    /// Optional delegation binding — if present, its JSON is included in the entry hash.
    /// PATENT CLAIM (NM-A4): scope-constrained audit trail binding.
    #[serde(default)]
    pub delegation_binding: Option<DelegationBinding>,
}

#[derive(Debug, Serialize)]
pub struct AppendResponse {
    pub trace_id: String,
    pub sequence: u64,
    pub entry_hash: String,
    pub appended_at: String,
}

// ── GET /v1/trace/{trace_id} ──────────────────────────────────────────────────

/// One entry as returned in the GET trace response.
#[derive(Debug, Serialize)]
pub struct TraceEntry {
    pub sequence: u64,
    pub event: String,
    pub data: Value,
    pub previous_hash: String,
    pub entry_hash: String,
    pub appended_at: String,
    /// Present when the entry was submitted under a specific AIP delegation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delegation_binding: Option<DelegationBinding>,
}

#[derive(Debug, Serialize)]
pub struct TraceResponse {
    pub trace_id: String,
    pub entries: Vec<TraceEntry>,
}

// ── GET /v1/trace/{trace_id}/verify ───────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct VerifyResponse {
    pub trace_id: String,
    pub valid: bool,
    pub entries: u64,
    /// Present only when the chain is broken — the sequence number of the first bad entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at_sequence: Option<u64>,
}

// ── GET /v1/trace/{trace_id}/export ──────────────────────────────────────────

/// The full trace payload that is signed.
#[derive(Debug, Serialize)]
pub struct ExportPayload {
    pub trace_id: String,
    pub entries: Vec<TraceEntry>,
    pub exported_at: String,
}

#[derive(Debug, Serialize)]
pub struct ExportResponse {
    pub payload: ExportPayload,
    /// Base64-encoded Ed25519 signature over the compact JSON of `payload`.
    pub signature: String,
    /// SHA-256 fingerprint of the Chrono signing key.
    pub key_fingerprint: String,
}

// ── GET /v1/trace/public-key ──────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct PublicKeyResponse {
    pub public_key_pem: String,
    pub key_fingerprint: String,
    pub algorithm: &'static str,
}

// ── GET /health ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub chain_algorithm: &'static str,
    pub signing_algorithm: &'static str,
    pub key_fingerprint: String,
}

// ── GET /v1/hash/lookup/{hash} ────────────────────────────────────────────────

/// Response from the PCE content hash lookup endpoint.
///
/// Searches the trace store for any trace whose first entry (the "begin" event)
/// contains a `content_hash` field matching the requested hash.  If found,
/// returns the verdict and VCP proof hash from that trace's pipeline_complete event.
#[derive(Debug, Serialize)]
pub struct HashLookupResponse {
    /// Whether a trace with this content_hash was found.
    pub found: bool,
    /// ISO 8601 timestamp of the previous evaluation, if found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluated_at: Option<String>,
    /// Verdict from the previous evaluation (from the ccvl_score event data).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict: Option<String>,
    /// VCP transaction proof hash from the previous evaluation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof_hash: Option<String>,
    /// Trace ID of the matching trace, for auditors.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
}

// ── Error ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub error: String,
}
