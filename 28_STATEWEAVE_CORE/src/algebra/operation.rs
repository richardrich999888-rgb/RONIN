use ed25519_dalek::{SigningKey, VerifyingKey, Signature, Signer, Verifier};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum OperationError {
    #[error("Invalid signature")]
    InvalidSignature,
    #[error("Serialization failed")]
    SerializationError,
    #[error("Crypto error: {0}")]
    CryptoError(String),
}

/// Lamport + wall clock timestamp for deterministic ordering
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp {
    pub lamport_clock: u64,
    pub wall_clock: i64,
}

impl Timestamp {
    pub fn new(lamport: u64, wall: i64) -> Self {
        Self {
            lamport_clock: lamport,
            wall_clock: wall,
        }
    }
}

/// Operation payload - the actual state transformation
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum OperationPayload {
    Set { key: String, value: i64 },
    Increment { key: String, delta: i64 },
    Decrement { key: String, delta: i64 },
    AddToSet { key: String, item: String },
    RemoveFromSet { key: String, item: String },
}

use serde_big_array::BigArray;

/// Core operation structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Operation {
    pub id: [u8; 32],
    pub issuer: [u8; 32], // PublicKey bytes
    pub timestamp: Timestamp,
    pub payload: OperationPayload,
    #[serde(with = "BigArray")]
    pub signature: [u8; 64], // Signature bytes
}

impl Operation {
    /// Create and sign a new operation
    pub fn new(
        payload: OperationPayload,
        timestamp: Timestamp,
        signing_key: &SigningKey,
    ) -> Result<Self, OperationError> {
        let issuer = signing_key.verifying_key().to_bytes();
        
        // Compute operation ID (hash of issuer + timestamp + payload)
        let mut hasher = Sha256::new();
        hasher.update(&issuer);
        hasher.update(&timestamp.lamport_clock.to_le_bytes());
        hasher.update(&timestamp.wall_clock.to_le_bytes());
        hasher.update(
            &serde_json::to_vec(&payload)
                .map_err(|_| OperationError::SerializationError)?,
        );
        let id: [u8; 32] = hasher.finalize().into();

        // Sign the operation ID
        let signature = signing_key.sign(&id).to_bytes();

        Ok(Operation {
            id,
            issuer,
            timestamp,
            payload,
            signature,
        })
    }

    /// Verify operation signature AND integrity
    pub fn verify(&self) -> Result<(), OperationError> {
        // First, recompute the ID to detect tampering
        let mut hasher = Sha256::new();
        hasher.update(&self.issuer);
        hasher.update(&self.timestamp.lamport_clock.to_le_bytes());
        hasher.update(&self.timestamp.wall_clock.to_le_bytes());
        hasher.update(
            &serde_json::to_vec(&self.payload)
                .map_err(|_| OperationError::SerializationError)?,
        );
        let computed_id: [u8; 32] = hasher.finalize().into();
        
        // Check if ID matches (tamper detection)
        if self.id != computed_id {
            return Err(OperationError::InvalidSignature);
        }
        
        // Then verify signature
        let verifying_key = VerifyingKey::from_bytes(&self.issuer)
            .map_err(|e| OperationError::CryptoError(e.to_string()))?;
        
        let signature = Signature::from_bytes(&self.signature);

        verifying_key
            .verify(&self.id, &signature)
            .map_err(|_| OperationError::InvalidSignature)
    }

    /// Deterministic ordering for operations
    pub fn causal_order(&self, other: &Self) -> std::cmp::Ordering {
        // First compare by timestamp
        match self.timestamp.cmp(&other.timestamp) {
            std::cmp::Ordering::Equal => {
                // Tie-break by operation ID (deterministic)
                self.id.cmp(&other.id)
            }
            ord => ord,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    #[test]
    fn test_operation_creation_and_verification() {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let payload = OperationPayload::Increment {
            key: "counter".to_string(),
            delta: 1,
        };

        let timestamp = Timestamp::new(1, 1000);
        let op = Operation::new(payload, timestamp, &signing_key).unwrap();

        // Verification should succeed
        assert!(op.verify().is_ok());
    }

    #[test]
    fn test_invalid_signature_fails() {
        let mut csprng = OsRng;
        let signing_key1 = SigningKey::generate(&mut csprng);
        let signing_key2 = SigningKey::generate(&mut csprng);

        let payload = OperationPayload::Set {
            key: "test".to_string(),
            value: 42,
        };

        let timestamp = Timestamp::new(1, 1000);
        let mut op = Operation::new(payload, timestamp, &signing_key1).unwrap();

        // Tamper with issuer (use different public key)
        op.issuer = signing_key2.verifying_key().to_bytes();

        // Verification should fail
        assert!(op.verify().is_err());
    }

    #[test]
    fn test_deterministic_ordering() {
        let mut csprng = OsRng;
        let signing_key = SigningKey::generate(&mut csprng);

        let op1 = Operation::new(
            OperationPayload::Increment {
                key: "a".to_string(),
                delta: 1,
            },
            Timestamp::new(1, 1000),
            &signing_key,
        )
        .unwrap();

        let op2 = Operation::new(
            OperationPayload::Increment {
                key: "b".to_string(),
                delta: 2,
            },
            Timestamp::new(2, 2000),
            &signing_key,
        )
        .unwrap();

        // op1 should come before op2
        assert_eq!(op1.causal_order(&op2), std::cmp::Ordering::Less);
        assert_eq!(op2.causal_order(&op1), std::cmp::Ordering::Greater);
    }
}
