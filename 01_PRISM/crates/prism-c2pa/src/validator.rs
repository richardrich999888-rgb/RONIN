//! PRISM + C2PA content validator.
//!
//! Implements the core validation matrix:
//!
//! | C2PA Status | EACD Score | Result |
//! |---|---|---|
//! | Valid, claims human | > 0.7 | VerifiedAuthentic |
//! | Valid, claims AI | < 0.3 | VerifiedSynthetic |
//! | Valid, claims human | < 0.3 | Suspicious |
//! | Valid, claims AI | > 0.7 | VerifiedAuthentic (mislabeled but real) |
//! | None/Invalid | Any | UnverifiedWithDetection |
//! | None + Uncertain | Uncertain | Unknown |
//!
//! PRISM adds active detection: C2PA tells you what the creator CLAIMS;
//! PRISM tells you what the content actually IS.

use crate::manifest_bridge::ManifestDefinition;
use crate::types::{PrismC2paError, TrustLevel};

// ═══════════════════════════════════════════════════════════════════════════
// Validation Report
// ═══════════════════════════════════════════════════════════════════════════

/// Complete validation result combining C2PA + PRISM signals.
#[derive(Debug, Clone)]
pub struct ValidationReport {
    /// Whether a structurally valid C2PA manifest was present
    pub has_c2pa_manifest: bool,
    /// Whether PRISM-specific assertions were found in the manifest
    pub has_prism_assertions: bool,
    /// EACD authenticity score [0, 1]
    pub eacd_score: f64,
    /// EACD classification string
    pub eacd_classification: String,
    /// EACD detection confidence [0, 1]
    pub eacd_confidence: f64,
    /// Whether MPCV BFT attestation was present
    pub has_mpcv_attestation: bool,
    /// MPCV verdict if present
    pub mpcv_verdict: Option<String>,
    /// Whether PQC signature was present and verified
    pub pqc_verified: Option<bool>,
    /// The computed trust level
    pub trust_level: TrustLevel,
}

// ═══════════════════════════════════════════════════════════════════════════
// Validator
// ═══════════════════════════════════════════════════════════════════════════

/// Validates content using both C2PA and PRISM pipelines.
///
/// Implements the PRISM validation matrix to compute a `TrustLevel`
/// that accounts for both the C2PA claim and the EACD detection result.
pub struct PrismC2paValidator;

impl PrismC2paValidator {
    /// Creates a new validator.
    pub fn new() -> Self {
        Self
    }

    /// Validates a manifest extraction result against an EACD score.
    ///
    /// # Arguments
    /// - `manifest`: The manifest to validate (may be absent if no C2PA was found)
    /// - `eacd_score`: EACD authenticity score in [0, 1] (always computed)
    /// - `eacd_classification`: EACD classification string
    /// - `eacd_confidence`: EACD detection confidence
    ///
    /// # Returns
    /// A `ValidationReport` with the computed `TrustLevel`.
    pub fn validate(
        &self,
        manifest: Option<&ManifestDefinition>,
        eacd_score: f64,
        eacd_classification: &str,
        eacd_confidence: f64,
    ) -> Result<ValidationReport, PrismC2paError> {
        let has_c2pa_manifest = manifest.is_some();
        let has_prism_assertions = manifest.map_or(false, |m| m.is_prism_enhanced());

        // Extract MPC attestation type if available
        let (has_mpcv_attestation, mpcv_verdict) = if let Some(m) = manifest {
            if let Some(v) = m.prism_assertions.get(crate::types::LABEL_MPCV) {
                let mpcv = crate::assertion_bridge::decode_mpcv_assertion(v)?;
                (true, Some(mpcv.attestation_type))
            } else {
                (false, None)
            }
        } else {
            (false, None)
        };

        // Compute trust level via validation matrix
        let trust_level = compute_trust_level(
            manifest,
            eacd_score,
            eacd_classification,
            eacd_confidence,
            &mpcv_verdict,
        );

        Ok(ValidationReport {
            has_c2pa_manifest,
            has_prism_assertions,
            eacd_score,
            eacd_classification: eacd_classification.to_string(),
            eacd_confidence,
            has_mpcv_attestation,
            mpcv_verdict,
            pqc_verified: None, // PQC verification requires the signer's public key
            trust_level,
        })
    }

    /// Verifies the PQC signature in a manifest against a Dilithium-3 public key.
    ///
    /// Returns `Some(true)` if the signature is valid, `Some(false)` if invalid,
    /// or `None` if no `prism.pqc.v1` assertion is present.
    pub fn verify_pqc(
        &self,
        manifest: &ManifestDefinition,
    ) -> Result<Option<bool>, PrismC2paError> {
        let pqc_value = match manifest.prism_assertions.get(crate::types::LABEL_PQC) {
            Some(v) => v,
            None => return Ok(None),
        };

        let pqc = crate::assertion_bridge::decode_pqc_assertion(pqc_value)?;

        let manifest_hash = hex::decode(&pqc.manifest_hash_hex)
            .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;
        let sig = hex::decode(&pqc.dilithium_signature_hex)
            .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;
        let pk = hex::decode(&pqc.dilithium_pk_hex)
            .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;

        let valid = crate::signer_adapter::DilithiumKeypair::verify(&pk, &manifest_hash, &sig)?;
        Ok(Some(valid))
    }
}

impl Default for PrismC2paValidator {
    fn default() -> Self {
        Self::new()
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Validation Matrix Logic
// ═══════════════════════════════════════════════════════════════════════════

/// Computes trust level from the full signal set.
fn compute_trust_level(
    manifest: Option<&ManifestDefinition>,
    eacd_score: f64,
    eacd_classification: &str,
    eacd_confidence: f64,
    mpcv_verdict: &Option<String>,
) -> TrustLevel {
    const NATURAL_THRESHOLD: f64 = 0.7;
    const AI_THRESHOLD: f64 = 0.3;

    let eacd_natural = eacd_score > NATURAL_THRESHOLD;
    let eacd_ai = eacd_score < AI_THRESHOLD;

    match manifest {
        None => {
            // No C2PA — detection only
            if eacd_classification == "Uncertain" && eacd_confidence < 0.5 {
                TrustLevel::Unknown
            } else {
                TrustLevel::UnverifiedWithDetection { eacd_score }
            }
        }
        Some(m) => {
            let claims_ai = m.ai_generated_claim;

            // Check if MPCV quorum agrees
            let mpcv_agrees = mpcv_verdict.as_deref().map(|v| {
                if eacd_natural { v == "Authentic" } else { v == "Synthetic" || v == "Manipulated" }
            });

            if claims_ai && eacd_ai {
                // Creator claims AI + EACD confirms AI → VerifiedSynthetic
                let confidence = combine_confidence(eacd_score, eacd_confidence, mpcv_agrees);
                TrustLevel::VerifiedSynthetic { confidence }
            } else if !claims_ai && eacd_natural {
                // Creator claims human-made + EACD confirms natural → VerifiedAuthentic
                let confidence = combine_confidence(eacd_score, eacd_confidence, mpcv_agrees);
                TrustLevel::VerifiedAuthentic { confidence }
            } else if claims_ai && eacd_natural {
                // Creator claims AI but EACD says natural → mislabeled but authentic
                let confidence = combine_confidence(eacd_score, eacd_confidence, mpcv_agrees);
                TrustLevel::VerifiedAuthentic { confidence }
            } else if !claims_ai && eacd_ai {
                // Creator claims human-made but EACD detects AI → Suspicious
                TrustLevel::Suspicious {
                    eacd_score,
                    c2pa_claim: "human-made".to_string(),
                }
            } else {
                // Uncertain EACD score
                TrustLevel::UnverifiedWithDetection { eacd_score }
            }
        }
    }
}

/// Combines EACD confidence with optional MPCV quorum agreement.
fn combine_confidence(eacd_score: f64, eacd_confidence: f64, mpcv_agrees: Option<bool>) -> f64 {
    let base = eacd_confidence * 0.7; // EACD contributes 70%
    let mpcv_bonus = match mpcv_agrees {
        Some(true) => 0.3,  // MPCV agrees: full bonus
        Some(false) => 0.0, // MPCV disagrees: no bonus
        None => 0.15,       // No MPCV: partial bonus
    };
    let _ = eacd_score; // used indirectly via classification threshold
    (base + mpcv_bonus).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_natural_content_no_c2pa_returns_unverified() {
        let validator = PrismC2paValidator::new();
        let report = validator.validate(None, 0.85, "Natural", 0.9).expect("validate ok");
        assert!(matches!(report.trust_level, TrustLevel::UnverifiedWithDetection { .. }));
        assert!(!report.has_c2pa_manifest);
    }

    #[test]
    fn test_uncertain_eacd_no_c2pa_returns_unknown() {
        let validator = PrismC2paValidator::new();
        let report = validator.validate(None, 0.5, "Uncertain", 0.3).expect("validate ok");
        assert!(matches!(report.trust_level, TrustLevel::Unknown));
    }

    #[test]
    fn test_valid_c2pa_human_claim_natural_eacd_returns_authentic() {
        let validator = PrismC2paValidator::new();
        let mut manifest = ManifestDefinition::new("photo.jpg", "image/jpeg");
        manifest.ai_generated_claim = false;

        let report = validator.validate(Some(&manifest), 0.82, "Natural", 0.95)
            .expect("validate ok");
        assert!(matches!(report.trust_level, TrustLevel::VerifiedAuthentic { .. }));
    }

    #[test]
    fn test_valid_c2pa_human_claim_ai_eacd_returns_suspicious() {
        let validator = PrismC2paValidator::new();
        let mut manifest = ManifestDefinition::new("photo.jpg", "image/jpeg");
        manifest.ai_generated_claim = false; // claims human

        let report = validator.validate(Some(&manifest), 0.15, "AiGenerated", 0.92)
            .expect("validate ok");
        assert!(matches!(report.trust_level, TrustLevel::Suspicious { .. }));
        if let TrustLevel::Suspicious { eacd_score, c2pa_claim } = report.trust_level {
            assert_eq!(eacd_score, 0.15);
            assert!(c2pa_claim.contains("human"));
        }
    }

    #[test]
    fn test_valid_c2pa_ai_claim_ai_eacd_returns_synthetic() {
        let validator = PrismC2paValidator::new();
        let mut manifest = ManifestDefinition::new("ai_art.jpg", "image/jpeg");
        manifest.ai_generated_claim = true; // claims AI

        let report = validator.validate(Some(&manifest), 0.12, "AiGenerated", 0.91)
            .expect("validate ok");
        assert!(matches!(report.trust_level, TrustLevel::VerifiedSynthetic { .. }));
    }

    #[test]
    fn test_validate_with_mpcv_assertion() {
        use crate::types::LABEL_MPCV;
        let validator = PrismC2paValidator::new();
        let mut manifest = ManifestDefinition::new("test.jpg", "image/jpeg");
        manifest.ai_generated_claim = false;

        let mpcv_data = serde_json::json!({
            "content_hash_hex": "abc",
            "attestation_type": "Authentic",
            "confidence": 0.95,
            "authentic_votes": 5,
            "synthetic_votes": 0,
            "manipulated_votes": 0,
            "uncertain_votes": 0,
            "committee_size": 5,
            "committee_root_hex": "def",
            "timestamp_ms": 1700000000000_u64,
            "master_signature_hex": "sig"
        });
        manifest.add_prism_assertion(LABEL_MPCV, &mpcv_data).expect("add ok");

        let report = validator.validate(Some(&manifest), 0.85, "Natural", 0.92)
            .expect("validate ok");
        assert!(report.has_mpcv_attestation);
        assert!(matches!(report.trust_level, TrustLevel::VerifiedAuthentic { .. }));
    }
}
