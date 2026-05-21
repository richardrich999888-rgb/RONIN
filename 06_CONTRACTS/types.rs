//! kairon-contracts — canonical inter-service types
//!
//! These are the ONLY data structures passed between KAIRON services.
//! Any change here is a breaking change for every service: bump the
//! crate version and update all callers in the same commit.
//!
//! Python equivalent: contracts/types.py (keep both files in sync).

use serde::{Deserialize, Serialize};

// ── Primitive aliases ─────────────────────────────────────────────────────────

/// UUID v4 in canonical hyphenated form: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx
pub type RequestId = String;

/// SHA-256 hex digest (64 lowercase hex characters).
pub type ContentHash = String;

/// ISO 8601 timestamp string, e.g. "2026-03-20T10:15:30.123Z".
pub type Timestamp = String;

// ── Enums ─────────────────────────────────────────────────────────────────────

/// Media type of the content being verified.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Image,
    Video,
    Text,
    Audio,
}

/// Final trust verdict produced by the CCVL scoring layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// Content passed all verification checks.
    Trusted,
    /// Content raised one or more flags; manual review recommended.
    Suspect,
    /// Content failed hard thresholds; pipeline rejected the request.
    Rejected,
}

// ── Core types ────────────────────────────────────────────────────────────────

/// Inbound verification request submitted to the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustRequest {
    /// Caller-supplied or gateway-generated UUID for this request.
    pub request_id: RequestId,

    /// SHA-256 hex digest of the raw content being verified.
    /// The gateway computes this; individual services MUST NOT re-hash
    /// the content payload to avoid double-processing.
    pub content_hash: ContentHash,

    pub content_type: ContentType,

    /// AIP-issued JWT authenticating the submitting agent.
    /// Empty string is valid during unauthenticated bootstrap.
    pub agent_token: String,

    /// ISO 8601 timestamp set by the caller at submission time.
    pub submitted_at: Timestamp,
}

/// Per-component scores collected by the gateway as it calls each service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentScores {
    /// PRISM ensemble detection score.
    /// 0.0 = confident human origin · 1.0 = confident AI/synthetic origin.
    pub prism_score: f64,

    /// Whether AIP successfully verified the agent_token JWT.
    pub aip_verified: bool,

    /// CCVL cross-channel verification score ∈ [0.0, 1.0].
    /// Higher = higher confidence in the assigned verdict.
    pub ccvl_score: f64,

    /// VCP content_classification_hash: deterministic fingerprint of the AI inference result.
    /// SHA3-256("content_hash={}&prism_score={:.6}&ccvl_score={:.6}&model_version={}").
    /// Same content evaluated by the same model always produces the same hash.
    /// PATENT CLAIM (NM-4 through NM-6): tamper-evidence for AI inference results.
    pub vcp_content_hash: String,

    /// VCP transaction_proof_hash: per-evaluation Chrono audit anchor.
    /// SHA3-256("content_classification_hash={}&timestamp={}&request_id={}").
    /// Differs per evaluation even for identical content.
    pub vcp_transaction_hash: String,
}

// ── KTS v1 (KAIRON Trust Standard) ───────────────────────────────────────────

/// KTS v1 tri-state decision verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum KtsTriStateVerdict {
    #[serde(rename = "AI")]
    Ai,
    #[serde(rename = "HUMAN")]
    Human,
    #[serde(rename = "UNCERTAIN")]
    Uncertain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsDecision {
    pub trust_score: f64,
    pub verdict: KtsTriStateVerdict,
    pub confidence: f64,
    pub risk_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsEvidenceBlock {
    pub provenance: String,
    pub entropy: String,
    pub statistical: String,
    pub consensus: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsSignalBlock {
    pub prism_score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entropy_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repetition_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub structure_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsExplainability {
    pub decision_basis: Vec<String>,
    pub evidence_block: KtsEvidenceBlock,
    pub signals: KtsSignalBlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsProvenanceFlags {
    pub c2pa: bool,
    pub signature: bool,
    pub timestamp: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsProvenance {
    pub source_type: String,
    pub metadata_score: f64,
    pub flags: KtsProvenanceFlags,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsIdentity {
    pub issuer: String,
    pub delegation_chain: Vec<String>,
    pub token_fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsProof {
    pub content_hash: String,
    pub decision_hash: String,
    pub proof_hash: String,
    pub signature: String,
    /// Base64-encoded Ed25519 public key (raw 32-byte key).
    pub public_key: String,
    pub key_fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsAudit {
    pub trace_id: String,
    pub timestamp: Timestamp,
    pub chain_position: u64,
    pub entry_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit_log_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsPolicy {
    pub policies_applied: Vec<String>,
    pub safety_bias_triggered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KtsResponseV1 {
    /// Stable version string for KTS payloads.
    pub version: String,
    pub decision: KtsDecision,
    pub explainability: KtsExplainability,
    pub provenance: KtsProvenance,
    pub identity: KtsIdentity,
    pub proof: KtsProof,
    pub audit: KtsAudit,
    pub policy: KtsPolicy,
}

/// Final response returned to the caller by the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustResponse {
    /// Echoes the request_id from TrustRequest.
    pub request_id: RequestId,

    /// Composite trust score ∈ [0.0, 1.0].
    /// Higher = more trustworthy (human/authentic) content.
    pub trust_score: f64,

    pub verdict: Verdict,

    pub components: ComponentScores,

    /// Chrono-issued deterministic trace identifier.
    /// Use this to look up the full audit log.
    pub trace_id: String,

    /// VCP transaction_proof_hash: per-evaluation Chrono audit anchor.
    pub transaction_proof_hash: String,

    /// VCP content_classification_hash: deterministic fingerprint of the AI inference result.
    /// PATENT CLAIM (NM-4 through NM-6): tamper-evidence for AI inference results.
    pub content_classification_hash: String,

    /// Stable URL to the Chrono audit log entry.
    pub audit_log_ref: String,

    /// ISO 8601 timestamp when the pipeline completed evaluation.
    pub evaluated_at: Timestamp,

    /// Total wall-clock latency from gateway receipt to response, in ms.
    pub latency_ms: u64,

    // ── v2 risk-aware decision fields (backward-compatible additions) ──────────
    /// CCVL tri-state verdict: "AI" | "HUMAN" | resolved via fusion + safety bias.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_verdict: Option<String>,

    /// Confidence in the decision, ∈ [0, 1].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,

    /// Risk level: "LOW" | "MEDIUM" | "HIGH" | "LOW_CONFIDENCE".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,

    /// Human-readable explanation of the CCVL decision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,

    /// Risk signals computed by PRISM (text content only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signals: Option<RiskSignals>,

    /// Aggregate provenance score from PCE ∈ [0.0, 1.0].
    /// None when PCE was unavailable or not applicable.
    /// 0.5 = neutral (no provenance metadata); higher = stronger evidence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance_score: Option<f64>,

    // ── Phase 16 — Explainability fields ──────────────────────────────────────
    /// 3–5 deterministic, signal-mapped reasons for the decision (EEE output).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision_basis: Option<Vec<String>>,

    /// Per-domain evidence strings (provenance / entropy / statistical / consensus).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<EvidenceBlock>,

    /// Step-by-step pipeline trace for full auditability.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explainability_trace: Option<Vec<String>>,

    /// Top-level score signals: prism, neca, provenance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score_signals: Option<ScoreSignals>,

    /// Cryptographic proof block for reproducibility.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<ProofBlock>,

    /// KAIRON Trust Standard v1 payload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kts: Option<KtsResponseV1>,

    /// Compatibility response mode used to generate this payload.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_mode: Option<String>,
}

/// Risk signals included in the v2 gateway response (mirrors PRISM's SignalBreakdown).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskSignals {
    pub entropy_score: f64,
    pub sentence_variance: f64,
    pub repetition_score: f64,
    pub structure_score: f64,
}

// ── Phase 16 — Explainability + Policy types ──────────────────────────────────

/// Per-domain evidence strings produced by EEE.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceBlock {
    /// PCE provenance evidence summary.
    pub provenance: String,
    /// NECA entropy evidence summary.
    pub entropy: String,
    /// PRISM statistical analysis summary.
    pub statistical: String,
    /// CCVL fusion consensus summary.
    pub consensus: String,
}

/// Numeric score signals exposed at the top level of the response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreSignals {
    pub prism_score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neca_score: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance_score: Option<f64>,
}

/// Cryptographic reproducibility proof included in every Phase 16 response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofBlock {
    pub trace_id: String,
    pub proof_hash: String,
    pub reproducible: bool,
}

// ── Canonical confidence (Phase 17 — single source of truth) ──────────────────

/// CANONICAL confidence computation.  Used by ALL services.
/// This is the ONLY place confidence is computed in the entire pipeline.
///
/// `confidence = abs(trust_score − 0.5) × 2`
///
/// Range: [0, 1].  0 = maximum uncertainty (trust_score = 0.5).
///                  1 = maximum confidence (trust_score = 0.0 or 1.0).
///
/// Phase 17 fix: eliminates the dual-computation bug where Policy used CCVL's
/// raw confidence and EEE recomputed it from trust_score, producing different
/// values and causing 574 G1 policy violations.
pub fn canonical_confidence(trust_score: f64) -> f64 {
    ((trust_score - 0.5).abs() * 2.0).clamp(0.0, 1.0)
}

// ── KVS canonical signing payload ─────────────────────────────────────────────

/// Build the domain-separated payload that Gateway signs and KVS verifies.
///
/// MUST be byte-identical between Gateway (kts.rs) and KVS (canonical.rs).
/// This is the canonical source of truth — both import from here.
///
/// Format: "KTSv1|{version}|{content_hash}|{decision_hash}|{proof_hash}|{trace_id}|{chain_position}"
pub fn build_canonical_signing_payload(
    version: &str,
    content_hash: &str,
    decision_hash: &str,
    proof_hash: &str,
    trace_id: &str,
    chain_position: u64,
) -> String {
    format!(
        "KTSv1|{}|{}|{}|{}|{}|{}",
        version, content_hash, decision_hash, proof_hash, trace_id, chain_position
    )
}

// ── AGE — Agent Governance Extension shared types ─────────────────────────────

/// Sentinel enforcement verdict for a single agent action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "reason")]
pub enum SentinelVerdict {
    Allow,
    Warn(String),
    Deny(String),
}

/// Governance audit entry — extends NM-A4 fields with AGE metadata.
/// Emitted by every AGE service via Chrono for every state-changing operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GovernanceAuditEntry {
    // ── NM-A4 identity fields ──────────────────────────────────────────────────
    pub authorizing_jti: String,
    pub effective_scope: String,
    pub chain_depth: u32,
    pub root_principal: String,

    // ── AGE extension fields ───────────────────────────────────────────────────
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentinel_verdict: Option<SentinelVerdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sentinel_policy_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compass_drift_distance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compass_trajectory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beacon_escalation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enforcement_zone: Option<u8>,

    /// AGE schema version — always "AGE-1.0".
    pub governance_version: String,
}

impl GovernanceAuditEntry {
    /// Create a minimal entry with defaults for all optional fields.
    pub fn new(
        authorizing_jti: impl Into<String>,
        effective_scope: impl Into<String>,
        chain_depth: u32,
        root_principal: impl Into<String>,
    ) -> Self {
        Self {
            authorizing_jti: authorizing_jti.into(),
            effective_scope: effective_scope.into(),
            chain_depth,
            root_principal: root_principal.into(),
            sentinel_verdict: None,
            sentinel_policy_hash: None,
            compass_drift_distance: None,
            compass_trajectory: None,
            beacon_escalation_id: None,
            enforcement_zone: None,
            governance_version: "AGE-1.0".to_owned(),
        }
    }
}

/// Typed governance events emitted via Tokio broadcast channels.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event_type")]
pub enum GovernanceEvent {
    ViolationDetected {
        agent_id: String,
        severity: String,
        reason: String,
    },
    AgentKilled {
        agent_id: String,
        reason: String,
    },
    DriftSignal {
        agent_id: String,
        distance: f64,
        trajectory: String,
    },
    EscalationCreated {
        escalation_id: String,
        class: String,
        agent_id: String,
    },
    EscalationTimeout {
        escalation_id: String,
    },
    HumanOverride {
        escalation_id: String,
        action: String,
    },
    AgreementFormed {
        pact_id: String,
        parties: Vec<String>,
    },
    PolicyReconciled {
        frameworks: Vec<String>,
        strategy: String,
    },
    LifecycleTransition {
        agent_id: String,
        from: String,
        to: String,
    },
    AttestationBroken {
        agent_id: String,
        reason: String,
    },
    SwarmAlert {
        swarm_id: String,
        alert_type: String,
    },
    BudgetExhausted {
        agent_id: String,
    },
    RollbackComplete {
        rollback_id: String,
    },
}
