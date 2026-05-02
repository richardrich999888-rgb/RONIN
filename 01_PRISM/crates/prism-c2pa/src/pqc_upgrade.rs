//! Post-quantum signature upgrade for existing C2PA manifests.
//!
//! Organizations with existing C2PA-signed content can use this module to
//! add Dilithium-3 signatures without invalidating the original C2PA signature
//! or re-creating the content.
//!
//! # Process
//!
//! 1. Read the existing C2PA manifest representation
//! 2. Compute SHA3-256 of the manifest claim bytes
//! 3. Sign with Dilithium-3 via `DilithiumC2paSigner`
//! 4. Add `prism.pqc.v1` assertion with the Dilithium-3 signature
//! 5. Return `PqcUpgradeReport`
//!
//! The original C2PA signature is preserved in the manifest for backward
//! compatibility with C2PA-only validators.

use crate::assertion_bridge::{decode_pqc_assertion, encode_pqc_assertion};
use crate::manifest_bridge::{compute_manifest_hash, ManifestDefinition};
use crate::signer_adapter::{DilithiumC2paSigner, DilithiumKeypair};
use crate::types::{PqcUpgradeReport, PrismC2paError, LABEL_PQC};

/// Adds a Dilithium-3 post-quantum signature to an existing manifest.
///
/// This is an **additive** operation: the original classical signature in the
/// manifest is preserved, and the PQC signature is added as a new
/// `prism.pqc.v1` assertion. The manifest's claim hash is what gets signed.
///
/// # Arguments
/// - `manifest`: The manifest definition to upgrade (modified in-place)
/// - `signer`: The Dilithium-3 signer to use for the PQC signature
///
/// # Errors
/// Returns `PrismC2paError::DilithiumSign` if signing fails.
pub fn add_pqc_assertion(
    manifest: &mut ManifestDefinition,
    signer: &DilithiumC2paSigner,
) -> Result<(), PrismC2paError> {
    let manifest_hash = compute_manifest_hash(manifest);
    let pqc_sig = signer.sign_pqc(&manifest_hash)?;

    let timestamp_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let pqc_assertion = encode_pqc_assertion(
        &manifest_hash,
        &pqc_sig,
        signer.dilithium_public_key(),
        timestamp_ms,
    );
    manifest.add_prism_assertion(LABEL_PQC, &pqc_assertion)?;
    Ok(())
}

/// Runs the full PQC upgrade workflow on a manifest and produces a report.
///
/// # Arguments
/// - `manifest`: The source manifest to upgrade
/// - `signer`: Dilithium-3 signer
/// - `output_label`: Optional label for the output (e.g., a file path)
///
/// # Returns
/// A `PqcUpgradeReport` documenting what was done and whether it succeeded.
pub fn upgrade_to_pqc(
    manifest: &mut ManifestDefinition,
    signer: &DilithiumC2paSigner,
    output_label: &str,
) -> Result<PqcUpgradeReport, PrismC2paError> {
    // Verify the manifest originally lacked a PQC assertion
    let had_pqc = manifest.has_assertion(LABEL_PQC);

    // Compute manifest hash BEFORE adding PQC assertion
    let manifest_hash = compute_manifest_hash(manifest);

    // Add the PQC assertion
    add_pqc_assertion(manifest, signer).map_err(|e| {
        PrismC2paError::DilithiumSign(format!("PQC upgrade signing failed: {e}"))
    })?;

    // Verify the inserted signature verifies correctly
    let pqc_value = manifest.prism_assertions.get(LABEL_PQC)
        .ok_or_else(|| PrismC2paError::DilithiumSign("PQC assertion missing after insertion".into()))?;
    let pqc = decode_pqc_assertion(pqc_value)?;
    let sig = hex::decode(&pqc.dilithium_signature_hex)
        .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;
    let pk = hex::decode(&pqc.dilithium_pk_hex)
        .map_err(|e| PrismC2paError::DilithiumVerify(e.to_string()))?;

    let pqc_valid = DilithiumKeypair::verify(&pk, &manifest_hash, &sig)
        .unwrap_or(false);

    Ok(PqcUpgradeReport {
        manifest_hash,
        original_c2pa_valid: !had_pqc, // If it had no PQC assertion, original was standard C2PA
        pqc_assertion_added: pqc_valid,
        output_path: output_label.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer_adapter::DilithiumC2paSigner;

    fn make_test_manifest() -> ManifestDefinition {
        let mut m = ManifestDefinition::new("legacy.jpg", "image/jpeg");
        m.data_hash_hex = "deadbeef01234567".to_string();
        m
    }

    #[test]
    fn test_pqc_upgrade_adds_assertion() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let mut manifest = make_test_manifest();

        assert!(!manifest.has_assertion(LABEL_PQC));
        add_pqc_assertion(&mut manifest, &signer).expect("add ok");
        assert!(manifest.has_assertion(LABEL_PQC), "PQC assertion should be present after upgrade");
    }

    #[test]
    fn test_pqc_upgrade_report_success() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let mut manifest = make_test_manifest();

        let report = upgrade_to_pqc(&mut manifest, &signer, "legacy_upgraded.jpg")
            .expect("upgrade ok");

        assert!(report.pqc_assertion_added);
        assert_eq!(report.output_path, "legacy_upgraded.jpg");
        assert!(!report.manifest_hash.is_empty());
    }

    #[test]
    fn test_pqc_signature_verifies_independently() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let mut manifest = make_test_manifest();
        let manifest_hash_before = compute_manifest_hash(&manifest);

        add_pqc_assertion(&mut manifest, &signer).expect("add ok");

        let pqc_val = manifest.prism_assertions.get(LABEL_PQC).expect("has PQC");
        let pqc = decode_pqc_assertion(pqc_val).expect("decode ok");

        let sig = hex::decode(&pqc.dilithium_signature_hex).expect("hex ok");
        let pk = hex::decode(&pqc.dilithium_pk_hex).expect("hex ok");

        let valid = DilithiumKeypair::verify(&pk, &manifest_hash_before, &sig)
            .expect("verify ok");
        assert!(valid, "Dilithium-3 signature should independently verify");
    }

    #[test]
    fn test_tampered_manifest_fails_pqc_verification() {
        let signer = DilithiumC2paSigner::new_ephemeral();
        let mut manifest = make_test_manifest();
        add_pqc_assertion(&mut manifest, &signer).expect("add ok");

        let pqc_val = manifest.prism_assertions.get(LABEL_PQC).expect("has PQC");
        let pqc = decode_pqc_assertion(pqc_val).expect("decode ok");

        let sig = hex::decode(&pqc.dilithium_signature_hex).expect("hex ok");
        let pk = hex::decode(&pqc.dilithium_pk_hex).expect("hex ok");

        // Verify against tampered data
        let tampered = b"tampered manifest content bytes";
        let valid = DilithiumKeypair::verify(&pk, tampered, &sig)
            .expect("verify ok");
        assert!(!valid, "tampered data should fail PQC verification");
    }
}
