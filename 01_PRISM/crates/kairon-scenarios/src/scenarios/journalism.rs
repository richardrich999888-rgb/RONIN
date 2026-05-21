//! SC-02: Journalism Photo Provenance
//!
//! A photojournalist captures a photo. The camera's PRISM integration
//! generates a CPC at capture time. Later, editors and readers verify
//! the photo's provenance. Tampered photos are detected.

use crate::content_samples;
use prism_core::{amis, cape};
use prism_crypto::PrismCrypto;
use prism_entropy::PrismEntropy;
use prism_storage::InMemoryIdentityRegistry;
use prism_types::certificate::GenerationParams;
use prism_types::content::Modality;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};
use prism_types::lineage::MerkleProof;

/// Set up a Camera entity and registry for journalism tests.
fn setup_camera() -> (PrismCrypto, prism_types::identity::AIEntityIdentity, InMemoryIdentityRegistry) {
    let crypto = PrismCrypto::new();
    let registry = InMemoryIdentityRegistry::new();

    let auth = Authorization {
        authorizer: b"ap-news-tech@ap.org".to_vec(),
        scope: b"photojournalism".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let camera = amis::register_ai_entity(
        EntityType::Camera,
        None,
        vec![Capability::ImageGeneration],
        &auth,
        &crypto,
        &crypto,
        None,
        &crypto,
        100,
        1000,
    )
    .unwrap();

    prism_core::ports::IdentityRegistry::register(&registry, &camera).unwrap();

    (crypto, camera, registry)
}

#[test]
fn test_sc02_camera_photo_certified_at_capture() {
    let (crypto, camera, _registry) = setup_camera();
    let entropy = PrismEntropy::new();

    // Simulate camera capturing a photo (use camera byte pattern)
    let photo = content_samples::camera_image_patterns()
        .into_iter()
        .next()
        .unwrap();

    let params = GenerationParams {
        model_id: "iPhone15-Camera".to_string(),
        prompt_hash: None,
        seed: 0,
        temperature: 0.0,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &photo.content,
        Modality::Image,
        &params,
        &camera,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    assert!(!cert.signature.is_empty(), "CPC must be signed");
    assert_eq!(cert.modality, Modality::Image);
    assert_eq!(cert.generator_id, camera.entity_id);

    println!("\n  SC-02: Camera photo certified with CPC (sig {} bytes)", cert.signature.0.len());
}

#[test]
fn test_sc02_photo_verified_later() {
    let (crypto, camera, registry) = setup_camera();
    let entropy = PrismEntropy::new();

    let photo = content_samples::camera_image_patterns()
        .into_iter()
        .next()
        .unwrap();

    let params = GenerationParams {
        model_id: "iPhone15-Camera".to_string(),
        prompt_hash: None,
        seed: 0,
        temperature: 0.0,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &photo.content,
        Modality::Image,
        &params,
        &camera,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    // Later: editor verifies the photo
    let verification = cape::verify_cpc(
        &photo.content,
        &cert,
        &registry,
        &crypto,
        &entropy,
        &crypto,
        &crypto,
        1.0,  // entropy tolerance
        256,  // perceptual hash threshold
    )
    .unwrap();

    assert!(verification.valid, "Original photo should pass verification");
    println!("\n  SC-02: Photo verified later — provenance confirmed");
}

#[test]
fn test_sc02_tampered_photo_detected() {
    let (crypto, camera, registry) = setup_camera();
    let entropy = PrismEntropy::new();

    let photo = content_samples::camera_image_patterns()
        .into_iter()
        .next()
        .unwrap();

    let params = GenerationParams {
        model_id: "iPhone15-Camera".to_string(),
        prompt_hash: None,
        seed: 0,
        temperature: 0.0,
        extra: vec![],
    };
    let lineage_proof = MerkleProof {
        leaf_index: 0,
        siblings: vec![],
        path_directions: vec![],
        root: camera.model_lineage_root,
    };

    let cert = cape::generate_cpc(
        &photo.content,
        Modality::Image,
        &params,
        &camera,
        &lineage_proof,
        &crypto,
        &crypto,
        &entropy,
        &crypto,
        1,
    )
    .unwrap();

    // Tamper with the photo (modify bytes)
    let mut tampered = photo.content.clone();
    for byte in tampered.iter_mut().take(100) {
        *byte ^= 0xFF;
    }

    let result = cape::verify_cpc(
        &tampered,
        &cert,
        &registry,
        &crypto,
        &entropy,
        &crypto,
        &crypto,
        1.0,
        256,
    );

    assert!(result.is_err(), "Tampered photo must fail CPC verification");
    println!("\n  SC-02: Tampered photo DETECTED — CPC verification failed");
}

#[test]
fn test_sc02_ai_image_without_camera_cpc() {
    // AI-generated image has no camera CPC — should get NoCertificate
    let ai_image = content_samples::diffusion_image_patterns()
        .into_iter()
        .next()
        .unwrap();

    let detector = prism_detection::EntropyCorrelationDetector::new();
    let result = prism_core::ports::DetectionPort::analyze(
        &detector,
        &ai_image.content,
        ai_image.content_type,
    )
    .unwrap();

    // Without CPC, the decision should reflect no certificate
    use prism_core::mpcv;
    use prism_types::verifier::AttestationType;

    let atype = mpcv::determine_attestation_type(
        result.aes.score,
        0.7,
        0.3,
        None,  // No CPC
        false, // No CPC to claim anything
    );

    assert!(
        atype == AttestationType::NoCertificate || atype == AttestationType::Uncertain,
        "AI image without CPC should be NoCertificate or Uncertain, got {:?}",
        atype
    );
    println!("\n  SC-02: AI image without CPC → {:?}", atype);
}
