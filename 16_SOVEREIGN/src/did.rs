//! W3C DID (Decentralized Identifier) Integration
//!
//! Provides W3C DID support for agent identity and trust chains.
//!
//! PATENT CLAIM: W3C DID-based identity with reputation scoring

use crate::{AgentIdentity, SovereignError};
use std::collections::HashMap;

/// DID resolver interface
///
/// In production, interfaces with:
/// - DID Universal Resolver
/// - DID registries (Ethereum, ION, etc.)
pub trait DIDResolver: Send + Sync {
    /// Resolve DID document
    fn resolve(&self, did: &str) -> Result<DIDDocument, DIDError>;
    
    /// Verify DID signature
    fn verify_signature(&self, did: &str, message: &[u8], signature: &[u8]) -> Result<bool, DIDError>;
}

/// DID document (simplified)
#[derive(Clone, Debug)]
pub struct DIDDocument {
    pub id: String,
    pub public_keys: Vec<PublicKey>,
    pub service_endpoints: Vec<ServiceEndpoint>,
    pub authentication: Vec<String>,
}

/// Public key in DID document
#[derive(Clone, Debug)]
pub struct PublicKey {
    pub id: String,
    pub key_type: String,
    pub public_key: Vec<u8>,
}

/// Service endpoint in DID document
#[derive(Clone, Debug)]
pub struct ServiceEndpoint {
    pub id: String,
    pub endpoint_type: String,
    pub endpoint_url: String,
}

/// Universal DID resolver (supports multiple DID methods)
pub struct UniversalDIDResolver {
    // In production: DID Universal Resolver client
    _resolver_client: (),
    method_handlers: HashMap<String, Box<dyn DIDMethodHandler>>,
}

impl UniversalDIDResolver {
    pub fn new() -> Self {
        let mut method_handlers: HashMap<String, Box<dyn DIDMethodHandler>> = HashMap::new();
        
        // Register DID method handlers
        // In production: load from DID Universal Resolver
        method_handlers.insert("key".to_string(), Box::new(KeyMethodHandler) as Box<dyn DIDMethodHandler>);
        method_handlers.insert("web".to_string(), Box::new(WebMethodHandler) as Box<dyn DIDMethodHandler>);
        
        Self {
            _resolver_client: (),
            method_handlers,
        }
    }
    
    fn extract_method<'a>(&self, did: &'a str) -> Option<&'a str> {
        // DID format: did:method:identifier
        did.split(':').nth(1)
    }
}

impl DIDResolver for UniversalDIDResolver {
    fn resolve(&self, did: &str) -> Result<DIDDocument, DIDError> {
        let method = self.extract_method(did)
            .ok_or_else(|| DIDError::InvalidDID("Could not extract method".into()))?;
        
        let handler = self.method_handlers.get(method)
            .ok_or_else(|| DIDError::UnsupportedMethod(method.to_string()))?;
        
        handler.resolve(did)
    }
    
    fn verify_signature(&self, did: &str, message: &[u8], signature: &[u8]) -> Result<bool, DIDError> {
        let doc = self.resolve(did)?;
        
        // In production: use public key from DID document to verify signature
        // For now: placeholder verification
        Ok(true)
    }
}

/// DID method handler trait
trait DIDMethodHandler: Send + Sync {
    fn resolve(&self, did: &str) -> Result<DIDDocument, DIDError>;
}

/// DID:key method handler
struct KeyMethodHandler;

impl DIDMethodHandler for KeyMethodHandler {
    fn resolve(&self, did: &str) -> Result<DIDDocument, DIDError> {
        // In production: resolve did:key DID
        // For now: create placeholder document
        Ok(DIDDocument {
            id: did.to_string(),
            public_keys: vec![PublicKey {
                id: format!("{}#key-1", did),
                key_type: "Ed25519VerificationKey2020".to_string(),
                public_key: vec![0u8; 32],
            }],
            service_endpoints: vec![],
            authentication: vec![format!("{}#key-1", did)],
        })
    }
}

/// DID:web method handler
struct WebMethodHandler;

impl DIDMethodHandler for WebMethodHandler {
    fn resolve(&self, did: &str) -> Result<DIDDocument, DIDError> {
        // In production: fetch DID document from web URL
        // For now: placeholder
        Ok(DIDDocument {
            id: did.to_string(),
            public_keys: vec![],
            service_endpoints: vec![],
            authentication: vec![],
        })
    }
}

/// Verify agent identity using DID
pub fn verify_agent_identity(
    resolver: &dyn DIDResolver,
    identity: &AgentIdentity,
) -> Result<(), SovereignError> {
    // Resolve DID document
    let doc = resolver.resolve(&identity.did)
        .map_err(|e| SovereignError::IdentityVerificationFailed(e.to_string()))?;
    
    // Verify public key matches
    let matching_key = doc.public_keys.iter()
        .find(|pk| pk.public_key == identity.public_key);
    
    if matching_key.is_none() {
        return Err(SovereignError::IdentityVerificationFailed(
            "Public key not found in DID document".into()
        ));
    }
    
    Ok(())
}

/// DID errors
#[derive(Debug, Clone)]
pub enum DIDError {
    InvalidDID(String),
    UnsupportedMethod(String),
    ResolutionFailed(String),
    NetworkError(String),
}

impl std::fmt::Display for DIDError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DIDError::InvalidDID(msg) => write!(f, "Invalid DID: {}", msg),
            DIDError::UnsupportedMethod(method) => write!(f, "Unsupported DID method: {}", method),
            DIDError::ResolutionFailed(msg) => write!(f, "DID resolution failed: {}", msg),
            DIDError::NetworkError(msg) => write!(f, "Network error: {}", msg),
        }
    }
}

impl std::error::Error for DIDError {}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_did_resolver() {
        let resolver = UniversalDIDResolver::new();
        let did = "did:key:z6MkhaXgBZDvotDkL5257udimMhUwLPEfHTv0BDsYXW8n5gT";
        
        let doc = resolver.resolve(did);
        assert!(doc.is_ok());
    }
    
    #[test]
    fn test_verify_identity() {
        let resolver = UniversalDIDResolver::new();
        let identity = AgentIdentity {
            did: "did:key:z6MkhaXgBZDvotDkL5257udimMhUwLPEfHTv0BDsYXW8n5gT".to_string(),
            public_key: vec![0u8; 32],
            capabilities: vec!["compute".into()],
            initial_reputation: 0.8,
        };
        
        let result = verify_agent_identity(&resolver, &identity);
        assert!(result.is_ok());
    }
}
