//! Phase 6 — End-to-End Pipeline.
//!
//! Connects ingest → attestation → anomaly → verification into a
//! single `verify_content_pipeline()` call that produces a final result.

use crate::anomaly::{self, AnomalyFlag, AnomalyReport};
use crate::attestation::{self, Attestation};
use crate::ingest::{self, NormalizedContent};
use crate::verification::{self, VerificationCertificate};
use prism_types::crypto::Hash256;
use prism_types::entropy::Classification;
use std::path::Path;

/// Final verification result from the pipeline.
#[derive(Clone, Debug)]
pub struct VerificationResult {
    /// Overall validity
    pub valid: bool,
    /// Content hash (SHA3-256)
    pub content_hash: Hash256,
    /// Content size in bytes
    pub content_size: usize,
    /// Entropy score from CAPE profiling
    pub entropy_score: f64,
    /// Anomaly score (0 = normal, 1 = anomalous)
    pub anomaly_score: f64,
    /// Anomaly flags
    pub anomaly_flags: Vec<AnomalyFlag>,
    /// Classification result
    pub classification: Classification,
    /// Number of validator signatures
    pub signature_count: usize,
    /// Whether quorum was met
    pub quorum_met: bool,
    /// Number of validators used
    pub validator_count: usize,
    /// Attestation details
    pub attestation: Option<Attestation>,
    /// Anomaly report details
    pub anomaly_report: Option<AnomalyReport>,
    /// Verification certificate
    pub certificate: Option<VerificationCertificate>,
}

/// Errors from the pipeline.
#[derive(Clone, Debug)]
pub enum PipelineError {
    IngestError(String),
    AttestationError(String),
    AnomalyError(String),
    VerificationError(String),
}

impl std::fmt::Display for PipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PipelineError::IngestError(e) => write!(f, "Ingest: {}", e),
            PipelineError::AttestationError(e) => write!(f, "Attestation: {}", e),
            PipelineError::AnomalyError(e) => write!(f, "Anomaly: {}", e),
            PipelineError::VerificationError(e) => write!(f, "Verification: {}", e),
        }
    }
}

/// Configuration for the pipeline.
pub struct PipelineConfig {
    /// Number of validators for quorum verification
    pub n_validators: usize,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self { n_validators: 4 }
    }
}

/// Run the full verification pipeline on a file.
///
/// Flow:
/// 1. Ingest content from file
/// 2. Generate attestation (CAPE CPC with Dilithium-3 signature)
/// 3. Run anomaly detection (EACD entropy analysis)
/// 4. Perform quorum verification (MPCV 2f+1)
/// 5. Produce final result
pub fn verify_file(path: &Path, config: &PipelineConfig) -> Result<VerificationResult, PipelineError> {
    let content = ingest::ingest_file(path)
        .map_err(|e| PipelineError::IngestError(e.to_string()))?;
    verify_content(&content, config)
}

/// Run the full verification pipeline on text content.
pub fn verify_text(text: &str, config: &PipelineConfig) -> Result<VerificationResult, PipelineError> {
    let content = ingest::ingest_text(text)
        .map_err(|e| PipelineError::IngestError(e.to_string()))?;
    verify_content(&content, config)
}

/// Run the full verification pipeline on normalized content.
pub fn verify_content(
    content: &NormalizedContent,
    config: &PipelineConfig,
) -> Result<VerificationResult, PipelineError> {
    // Phase 2: Attestation
    let attestation = attestation::create_attestation(content)
        .map_err(|e| PipelineError::AttestationError(e.to_string()))?;

    // Phase 3: Anomaly detection
    let anomaly_report = anomaly::detect_anomaly(content)
        .map_err(|e| PipelineError::AnomalyError(e.to_string()))?;

    // Phase 5: Quorum verification
    let certificate = verification::verify_with_quorum(content, &attestation, config.n_validators)
        .map_err(|e| PipelineError::VerificationError(e.to_string()))?;

    // Determine overall validity:
    // - Attestation was signed successfully
    // - Quorum was reached
    // - Anomaly score is not critically high
    let valid = certificate.quorum_met
        && !attestation.certificate.signature.is_empty()
        && anomaly_report.anomaly_score < 0.9;

    Ok(VerificationResult {
        valid,
        content_hash: content.content_hash,
        content_size: content.size,
        entropy_score: attestation.entropy_score,
        anomaly_score: anomaly_report.anomaly_score,
        anomaly_flags: anomaly_report.flags.clone(),
        classification: anomaly_report.classification,
        signature_count: certificate.attestation.verifier_signatures.len(),
        quorum_met: certificate.quorum_met,
        validator_count: config.n_validators,
        attestation: Some(attestation),
        anomaly_report: Some(anomaly_report),
        certificate: Some(certificate),
    })
}

/// Format a verification result as a human-readable string.
pub fn format_result(result: &VerificationResult) -> String {
    let mut output = String::new();

    output.push_str("╔══════════════════════════════════════════════════════════╗\n");
    output.push_str("║           PRISM Content Verification Report             ║\n");
    output.push_str("╠══════════════════════════════════════════════════════════╣\n");

    // Verdict
    let verdict = if result.valid { "✅ VALID" } else { "❌ INVALID" };
    output.push_str(&format!("║  Verdict:        {:<39} ║\n", verdict));

    // Content info
    output.push_str(&format!(
        "║  Content Hash:   {:64} ║\n",
        hex_encode(&result.content_hash)
    ));
    output.push_str(&format!(
        "║  Content Size:   {:<39} ║\n",
        format!("{} bytes", result.content_size)
    ));

    output.push_str("╠══════════════════════════════════════════════════════════╣\n");

    // Entropy
    output.push_str(&format!(
        "║  Entropy Score:  {:<39} ║\n",
        format!("{:.4} bits", result.entropy_score)
    ));

    // Anomaly
    output.push_str(&format!(
        "║  Anomaly Score:  {:<39} ║\n",
        format!("{:.4}", result.anomaly_score)
    ));
    output.push_str(&format!(
        "║  Classification: {:<39} ║\n",
        format!("{:?}", result.classification)
    ));

    // Flags
    if result.anomaly_flags.is_empty() {
        output.push_str("║  Anomaly Flags:  (none)                                  ║\n");
    } else {
        let flags_str: Vec<String> = result.anomaly_flags.iter().map(|f| f.to_string()).collect();
        output.push_str(&format!(
            "║  Anomaly Flags:  {:<39} ║\n",
            flags_str.join(", ")
        ));
    }

    output.push_str("╠══════════════════════════════════════════════════════════╣\n");

    // Quorum
    output.push_str(&format!(
        "║  Quorum Met:     {:<39} ║\n",
        if result.quorum_met { "YES" } else { "NO" }
    ));
    output.push_str(&format!(
        "║  Validators:     {:<39} ║\n",
        result.validator_count
    ));
    output.push_str(&format!(
        "║  Signatures:     {:<39} ║\n",
        result.signature_count
    ));

    output.push_str("╚══════════════════════════════════════════════════════════╝\n");

    output
}

/// Encode bytes as hex string.
fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_pipeline_text() {
        let config = PipelineConfig::default();
        let result = verify_text(
            "This is test content for the PRISM verification pipeline.",
            &config,
        )
        .unwrap();

        assert!(result.valid);
        assert!(result.entropy_score > 0.0);
        assert!(result.anomaly_score >= 0.0);
        assert!(result.quorum_met);
        assert!(result.signature_count > 0);
        assert!(result.attestation.is_some());
        assert!(result.certificate.is_some());
    }

    #[test]
    fn test_full_pipeline_binary() {
        let data: Vec<u8> = (0..4096).map(|i| ((i * 7 + 13) % 256) as u8).collect();
        let content =
            ingest::ingest_bytes(data, prism_types::content::ContentType::Photograph).unwrap();
        let config = PipelineConfig::default();
        let result = verify_content(&content, &config).unwrap();

        assert!(result.entropy_score > 0.0);
        assert!(result.quorum_met);
    }

    #[test]
    fn test_format_result_contains_verdict() {
        let config = PipelineConfig::default();
        let result = verify_text("test content", &config).unwrap();
        let formatted = format_result(&result);

        assert!(formatted.contains("VALID") || formatted.contains("INVALID"));
        assert!(formatted.contains("Entropy Score"));
        assert!(formatted.contains("Anomaly Score"));
        assert!(formatted.contains("Quorum Met"));
    }
}
