//! CBOR codec for VCP message payloads.
//!
//! Uses `ciborium` for CBOR encoding/decoding. All VCP messages
//! use CBOR as the payload serialization format.

use crate::errors::WireError;
use serde::{Deserialize, Serialize};

/// Encode a serializable value to CBOR bytes.
pub fn encode_cbor<T: Serialize>(value: &T) -> Result<Vec<u8>, WireError> {
    let mut buf = Vec::new();
    ciborium::into_writer(value, &mut buf)
        .map_err(|e| WireError::CborEncode(e.to_string()))?;
    Ok(buf)
}

/// Decode CBOR bytes to a typed value.
pub fn decode_cbor<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, WireError> {
    ciborium::from_reader(bytes)
        .map_err(|e| WireError::CborDecode(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    struct TestPayload {
        agent_id: Vec<u8>,
        level: u8,
        message: String,
    }

    #[test]
    fn roundtrip_struct() {
        let original = TestPayload {
            agent_id: vec![1, 2, 3, 4],
            level: 3,
            message: "hello VCP".to_string(),
        };
        let encoded = encode_cbor(&original).unwrap();
        let decoded: TestPayload = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn roundtrip_u64() {
        let original: u64 = 42_000_000;
        let encoded = encode_cbor(&original).unwrap();
        let decoded: u64 = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn roundtrip_string() {
        let original = "VCP v0.2.0 wire protocol".to_string();
        let encoded = encode_cbor(&original).unwrap();
        let decoded: String = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn roundtrip_vec_u8() {
        let original: Vec<u8> = (0..=255).collect();
        let encoded = encode_cbor(&original).unwrap();
        let decoded: Vec<u8> = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn roundtrip_empty_struct() {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        struct Empty {}
        let original = Empty {};
        let encoded = encode_cbor(&original).unwrap();
        let decoded: Empty = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }

    #[test]
    fn decode_invalid_cbor() {
        let result: Result<u64, _> = decode_cbor(&[0xFF, 0xFF, 0xFF]);
        assert!(result.is_err());
    }

    #[test]
    fn decode_type_mismatch() {
        let encoded = encode_cbor(&"hello").unwrap();
        let result: Result<u64, _> = decode_cbor(&encoded);
        assert!(result.is_err());
    }

    #[test]
    fn cbor_is_compact() {
        let original: u64 = 42;
        let encoded = encode_cbor(&original).unwrap();
        // CBOR encodes small integers very compactly (1 byte for 0-23)
        assert!(encoded.len() <= 2);
    }

    #[test]
    fn roundtrip_nested() {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        struct Inner {
            value: u32,
        }
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        struct Outer {
            name: String,
            inner: Inner,
        }
        let original = Outer {
            name: "test".to_string(),
            inner: Inner { value: 99 },
        };
        let encoded = encode_cbor(&original).unwrap();
        let decoded: Outer = decode_cbor(&encoded).unwrap();
        assert_eq!(decoded, original);
    }
}
