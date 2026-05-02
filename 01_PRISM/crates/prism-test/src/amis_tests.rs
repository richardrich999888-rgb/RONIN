//! AMIS integration tests with real Dilithium-3 signatures.

use prism_core::amis;
use prism_crypto::PrismCrypto;
use prism_types::crypto::DilithiumSignature;
use prism_types::identity::{Authorization, Capability, EntityType};

#[test]
fn test_register_base_model_real_crypto() {
    let crypto = PrismCrypto::new();

    let auth = Authorization {
        authorizer: b"admin@company.com".to_vec(),
        scope: b"text-generation".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]), // Placeholder auth sig
    };

    let identity = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None, // base model
        vec![Capability::TextGeneration, Capability::Reasoning],
        &auth,
        &crypto, // KeyGenerator
        &crypto, // Signer
        None,    // No parent signer
        &crypto, // Hasher
        100,     // max lineage depth
        1000,    // current time
    )
    .unwrap();

    assert!(!identity.entity_id.is_none());
    assert_eq!(identity.entity_type, EntityType::LargeLanguageModel);
    assert_eq!(identity.capabilities.len(), 2);
    assert!(!identity.revoked);
    assert!(!identity.signature.is_empty());
}

#[test]
fn test_register_and_verify_identity_real_crypto() {
    let crypto = PrismCrypto::new();

    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"all".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    let identity = amis::register_ai_entity(
        EntityType::ImageGenerationModel,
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

    // Verify with real crypto — self-signature should be valid
    let result = amis::verify_entity_identity(&identity, None, &crypto);
    assert!(result.is_ok());
    assert!(result.unwrap());
}

#[test]
fn test_register_derived_model_with_parent() {
    let parent_crypto = PrismCrypto::new();
    let child_crypto = PrismCrypto::new();

    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"all".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    // Register parent (base model)
    let parent = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None,
        vec![Capability::TextGeneration],
        &auth,
        &parent_crypto,
        &parent_crypto,
        None,
        &parent_crypto,
        100,
        1000,
    )
    .unwrap();

    // Register child (fine-tuned from parent)
    let child = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        Some(&parent),
        vec![Capability::TextGeneration, Capability::CodeGeneration],
        &auth,
        &child_crypto,
        &child_crypto,
        Some(&parent_crypto as &dyn prism_core::ports::Signer),
        &child_crypto,
        100,
        2000,
    )
    .unwrap();

    assert!(child.parent_entity.is_some());
    assert!(!child.signature.is_empty());
    assert!(!child.issuer_signature.is_empty());
}

#[test]
fn test_lineage_depth_limit() {
    let crypto = PrismCrypto::new();

    let auth = Authorization {
        authorizer: b"admin".to_vec(),
        scope: b"all".to_vec(),
        timestamp: 1000,
        signature: DilithiumSignature(vec![0xAA; 32]),
    };

    // Create a base model
    let model = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        None,
        vec![Capability::TextGeneration],
        &auth,
        &crypto,
        &crypto,
        None,
        &crypto,
        1, // max depth = 1 (only base model allowed)
        1000,
    )
    .unwrap();

    // Try to derive — should fail
    let result = amis::register_ai_entity(
        EntityType::LargeLanguageModel,
        Some(&model),
        vec![Capability::TextGeneration],
        &auth,
        &crypto,
        &crypto,
        Some(&crypto as &dyn prism_core::ports::Signer),
        &crypto,
        1,
        2000,
    );

    assert!(result.is_err());
}
