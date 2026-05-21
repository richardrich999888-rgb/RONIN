use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ═══════════════════════════════════════════════════════════════
// INPUT SCHEMA
// ═══════════════════════════════════════════════════════════════

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct VerifyRequest {
    pub content: ContentSpec,
    pub metadata: MetadataSpec,
    pub options: Option<OptionsSpec>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ContentSpec {
    #[serde(rename = "type")]
    pub doc_type: String, // "text" | "image" | "video" | "audio"
    pub data: String,     // raw content OR base64 OR URL
    pub hash: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct MetadataSpec {
    pub agent_id: String,
    pub signature: String,
    pub timestamp: u64,
    pub source: Option<String>,
    #[serde(default)]
    pub watermarks: Vec<String>,
    pub context: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct OptionsSpec {
    #[serde(default)]
    pub require_replay: bool,
    #[serde(default)]
    pub strict_mode: bool,
    pub compliance_mode: Option<String>,
}

// ═══════════════════════════════════════════════════════════════
// OUTPUT SCHEMA
// ═══════════════════════════════════════════════════════════════

#[derive(Debug, Serialize, Clone)]
pub struct VerifyResponse {
    pub verdict: String,
    pub trust_score: f64,
    pub confidence: f64,
    pub risk_level: String, // "low" | "medium" | "high" | "critical"
    pub signals: SignalsSpec,
    pub explanation: ExplanationSpec,
    pub audit: AuditSpec,
}

#[derive(Debug, Serialize, Clone)]
pub struct SignalsSpec {
    pub identity: IdentitySignal,
    pub detection: DetectionSignal,
    pub watermark: WatermarkSignal,
}

#[derive(Debug, Serialize, Clone)]
pub struct IdentitySignal {
    pub verified: bool,
    pub score: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct DetectionSignal {
    pub ai_probability: f64,
}

#[derive(Debug, Serialize, Clone)]
pub struct WatermarkSignal {
    pub valid: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct ExplanationSpec {
    pub summary: String,
    pub factors: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct AuditSpec {
    pub trace_id: String,
    pub timestamp: u64,
    pub input_hash: String,
    pub replay_available: bool,
}
