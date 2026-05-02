//! KTS v1 helpers: deterministic hashing and Ed25519 signing.

use std::{fs, path::Path};

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signer, SigningKey};
use kairon_contracts::{
    KtsAudit, KtsDecision, KtsExplainability, KtsIdentity, KtsProvenance, KtsTriStateVerdict,
};
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};

pub struct KtsSigningKey {
    signing_key: SigningKey,
    pub public_key_b64: String,
    pub key_fingerprint: String,
}

impl KtsSigningKey {
    pub fn load_or_generate(path: &str) -> Result<Self, String> {
        let key_bytes = if Path::new(path).exists() {
            let raw = fs::read_to_string(path)
                .map_err(|e| format!("failed to read KTS signing key {}: {e}", path))?;
            let trimmed = raw.trim();
            let decoded = hex::decode(trimmed)
                .map_err(|e| format!("invalid KTS key hex in {}: {e}", path))?;
            let arr: [u8; 32] = decoded
                .as_slice()
                .try_into()
                .map_err(|_| format!("KTS key in {} must be 32 bytes (hex)", path))?;
            arr
        } else {
            let mut rng = OsRng;
            let sk = SigningKey::generate(&mut rng);
            let secret = sk.to_bytes();
            let encoded = hex::encode(secret);
            if let Some(parent) = Path::new(path).parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create key dir {}: {e}", parent.display()))?;
            }
            fs::write(path, format!("{encoded}\n"))
                .map_err(|e| format!("failed to persist KTS signing key {}: {e}", path))?;
            secret
        };

        let signing_key = SigningKey::from_bytes(&key_bytes);
        let public = signing_key.verifying_key().to_bytes();
        Ok(Self {
            signing_key,
            public_key_b64: STANDARD.encode(public),
            key_fingerprint: sha256_hex_bytes(&public),
        })
    }

    pub fn sign_b64(&self, payload: &str) -> String {
        let sig = self.signing_key.sign(payload.as_bytes());
        STANDARD.encode(sig.to_bytes())
    }
}

pub fn parse_kts_verdict(v: &str) -> KtsTriStateVerdict {
    match v {
        "AI" => KtsTriStateVerdict::Ai,
        "HUMAN" => KtsTriStateVerdict::Human,
        _ => KtsTriStateVerdict::Uncertain,
    }
}

pub fn bool_from_text(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

pub fn token_fingerprint(token: &str) -> String {
    sha256_hex_str(token)
}

pub fn sha256_hex_str(v: &str) -> String {
    sha256_hex_bytes(v.as_bytes())
}

pub fn sha256_hex_bytes(v: &[u8]) -> String {
    hex::encode(Sha256::digest(v))
}

/// Deterministic decision hash over normalized KTS fields.
pub fn compute_decision_hash(
    decision: &KtsDecision,
    explainability: &KtsExplainability,
    provenance: &KtsProvenance,
    identity: &KtsIdentity,
) -> String {
    let verdict = match decision.verdict {
        KtsTriStateVerdict::Ai => "AI",
        KtsTriStateVerdict::Human => "HUMAN",
        KtsTriStateVerdict::Uncertain => "UNCERTAIN",
    };
    let basis = explainability.decision_basis.join("||");
    let delegation = identity.delegation_chain.join("->");
    let signals = &explainability.signals;
    let canonical = format!(
        "{:.6}|{}|{:.6}|{}|{}|{}|{}|{}|{}|{:.6}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        decision.trust_score,
        verdict,
        decision.confidence,
        decision.risk_level,
        basis,
        explainability.evidence_block.provenance,
        explainability.evidence_block.entropy,
        explainability.evidence_block.statistical,
        explainability.evidence_block.consensus,
        signals.prism_score,
        signals
            .neca_score
            .map(|v| format!("{:.6}", v))
            .unwrap_or_else(|| "NA".to_owned()),
        signals
            .provenance_score
            .map(|v| format!("{:.6}", v))
            .unwrap_or_else(|| "NA".to_owned()),
        provenance.source_type,
        format!("{:.6}", provenance.metadata_score),
        if provenance.flags.c2pa { "1" } else { "0" },
        if provenance.flags.signature { "1" } else { "0" },
        if provenance.flags.timestamp { "1" } else { "0" },
        identity.issuer,
        format!("{}|{}", identity.token_fingerprint, delegation),
    );
    sha256_hex_str(&canonical)
}

/// Deterministic proof hash binding decision + audit position.
pub fn compute_proof_hash(content_hash: &str, decision_hash: &str, audit: &KtsAudit) -> String {
    let canonical = format!(
        "{}|{}|{}|{}|{}|{}",
        content_hash,
        decision_hash,
        audit.trace_id,
        audit.timestamp,
        audit.chain_position,
        audit.entry_hash
    );
    sha256_hex_str(&canonical)
}

/// Domain-separated payload signed with Ed25519.
pub fn signature_payload(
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
