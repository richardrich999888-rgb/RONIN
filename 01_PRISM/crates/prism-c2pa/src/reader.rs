//! PRISM-enhanced C2PA content reader.
//!
//! Reads a manifest (or content bytes directly) and returns a `PrismC2paReport`
//! combining C2PA manifest data, EACD detection results, MPCV attestation, and
//! the computed `TrustLevel`.

use crate::assertion_bridge::decode_eacd_assertion;
use crate::manifest_bridge::{extract_from_manifest, ManifestDefinition};
use crate::types::{PrismC2paError, TrustLevel, LABEL_EACD};
use crate::validator::PrismC2paValidator;

// ═══════════════════════════════════════════════════════════════════════════
// Report Types
// ═══════════════════════════════════════════════════════════════════════════

/// The complete PRISM + C2PA analysis report for a piece of content.
#[derive(Debug, Clone)]
pub struct PrismC2paReport {
    /// Whether a valid C2PA manifest was found
    pub has_c2pa_manifest: bool,
    /// Whether PRISM assertions were found in the manifest
    pub has_prism_assertions: bool,
    /// EACD authenticity entropy score [0, 1]
    pub eacd_score: f64,
    /// EACD classification: "Natural", "AiGenerated", "Uncertain", "Manipulated"
    pub eacd_classification: String,
    /// EACD detection confidence [0, 1]
    pub eacd_confidence: f64,
    /// MPCV attestation type if present
    pub mpcv_verdict: Option<String>,
    /// Whether the Dilithium-3 PQC signature was verified
    pub pqc_verified: Option<bool>,
    /// Combined trust level
    pub trust_level: TrustLevel,
    /// Content hash from the manifest (hex)
    pub content_hash_hex: Option<String>,
}

impl PrismC2paReport {
    /// Returns true if the content is considered suspicious (C2PA vs EACD mismatch).
    pub fn is_suspicious(&self) -> bool {
        matches!(self.trust_level, TrustLevel::Suspicious { .. })
    }

    /// Returns true if content is fully verified authentic.
    pub fn is_verified_authentic(&self) -> bool {
        matches!(self.trust_level, TrustLevel::VerifiedAuthentic { .. })
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Reader
// ═══════════════════════════════════════════════════════════════════════════

/// Reads and analyzes content manifests using both C2PA and PRISM pipelines.
///
/// # Pipeline
///
/// 1. Parse the `ManifestDefinition` (or none if no C2PA manifest present)
/// 2. Extract any existing PRISM assertions
/// 3. If `prism.eacd.v1` is present, use its score; otherwise use fallback
/// 4. Run PRISM validation matrix
/// 5. Return `PrismC2paReport` with all findings
pub struct PrismC2paReader {
    validator: PrismC2paValidator,
}

impl PrismC2paReader {
    /// Creates a new reader.
    pub fn new() -> Self {
        Self {
            validator: PrismC2paValidator::new(),
        }
    }

    /// Analyzes a `ManifestDefinition` and content metadata.
    ///
    /// If the manifest already contains a `prism.eacd.v1` assertion, that score
    /// is used. Otherwise, a placeholder score is used (real EACD runs in the
    /// detection process, not during read-only analysis).
    ///
    /// # Errors
    /// Returns an error if assertions cannot be decoded or validation fails.
    pub fn analyze_manifest(
        &self,
        manifest: Option<&ManifestDefinition>,
    ) -> Result<PrismC2paReport, PrismC2paError> {
        let (eacd_score, eacd_classification, eacd_confidence) =
            self.extract_or_default_eacd(manifest)?;

        let extraction = if let Some(m) = manifest {
            Some(extract_from_manifest(m)?)
        } else {
            None
        };

        let pqc_verified = if let Some(m) = manifest {
            self.validator.verify_pqc(m)?
        } else {
            None
        };

        let report = self.validator.validate(
            manifest,
            eacd_score,
            &eacd_classification,
            eacd_confidence,
        )?;

        let content_hash_hex = extraction.as_ref().and_then(|e| e.content_hash_hex.clone());

        Ok(PrismC2paReport {
            has_c2pa_manifest: report.has_c2pa_manifest,
            has_prism_assertions: report.has_prism_assertions,
            eacd_score: report.eacd_score,
            eacd_classification: report.eacd_classification,
            eacd_confidence: report.eacd_confidence,
            mpcv_verdict: report.mpcv_verdict,
            pqc_verified,
            trust_level: report.trust_level,
            content_hash_hex,
        })
    }

    /// Extracts the EACD score from a manifest's `prism.eacd.v1` assertion,
    /// or returns a conservative default if no assertion is present.
    fn extract_or_default_eacd(
        &self,
        manifest: Option<&ManifestDefinition>,
    ) -> Result<(f64, String, f64), PrismC2paError> {
        if let Some(m) = manifest {
            if let Some(v) = m.prism_assertions.get(LABEL_EACD) {
                let eacd = decode_eacd_assertion(v)?;
                return Ok((eacd.aes_score, eacd.classification, eacd.confidence));
            }
        }
        // No EACD assertion — conservative unknown; caller should run EACD pass
        Ok((0.5, "Uncertain".to_string(), 0.0))
    }
}

impl Default for PrismC2paReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assertion_types::EacdAssertionV1;
    use crate::types::LABEL_EACD;

    fn make_manifest_with_eacd(score: f64, classification: &str, ai_claim: bool) -> ManifestDefinition {
        let mut m = ManifestDefinition::new("test.jpg", "image/jpeg");
        m.data_hash_hex = "abc123".to_string();
        m.ai_generated_claim = ai_claim;
        let eacd = EacdAssertionV1 {
            aes_score: score,
            confidence: 0.9,
            modality: "Image".to_string(),
            classification: classification.to_string(),
            detector_version: 1,
            features: crate::assertion_types::EntropyFeaturesDto {
                global: 7.2, spatial: 6.5, spectral: 7.0,
                color_cross: 0.3, noise_residual: 5.8, temporal: None,
            },
        };
        m.add_prism_assertion(LABEL_EACD, &eacd).expect("add ok");
        m
    }

    #[test]
    fn test_reader_no_manifest_returns_unverified() {
        let reader = PrismC2paReader::new();
        let report = reader.analyze_manifest(None).expect("analyze ok");
        assert!(!report.has_c2pa_manifest);
        assert!(matches!(report.trust_level, TrustLevel::Unknown));
    }

    #[test]
    fn test_reader_natural_content_c2pa_authentic() {
        let reader = PrismC2paReader::new();
        let manifest = make_manifest_with_eacd(0.88, "Natural", false);
        let report = reader.analyze_manifest(Some(&manifest)).expect("analyze ok");
        assert!(report.has_c2pa_manifest);
        assert!(matches!(report.trust_level, TrustLevel::VerifiedAuthentic { .. }));
    }

    #[test]
    fn test_reader_ai_content_human_claim_suspicious() {
        let reader = PrismC2paReader::new();
        let manifest = make_manifest_with_eacd(0.12, "AiGenerated", false); // claims human
        let report = reader.analyze_manifest(Some(&manifest)).expect("analyze ok");
        assert!(report.is_suspicious());
    }

    #[test]
    fn test_reader_ai_content_ai_claim_synthetic() {
        let reader = PrismC2paReader::new();
        let manifest = make_manifest_with_eacd(0.10, "AiGenerated", true); // claims AI
        let report = reader.analyze_manifest(Some(&manifest)).expect("analyze ok");
        assert!(matches!(report.trust_level, TrustLevel::VerifiedSynthetic { .. }));
    }

    #[test]
    fn test_reader_extracts_content_hash() {
        let reader = PrismC2paReader::new();
        let manifest = make_manifest_with_eacd(0.9, "Natural", false);
        let report = reader.analyze_manifest(Some(&manifest)).expect("analyze ok");
        assert_eq!(report.content_hash_hex, Some("abc123".to_string()));
    }
}
