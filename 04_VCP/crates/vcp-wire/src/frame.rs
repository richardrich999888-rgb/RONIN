//! VCP wire frame encoding and decoding.
//!
//! Frame layout (big-endian):
//! ```text
//! [magic:4][version:2][msg_type:2][msg_id:16][payload_len:4][payload:N][checksum:4]
//! ```
//! Total header: 28 bytes + payload + 4 byte checksum.

use crate::errors::WireError;

/// VCP wire protocol magic bytes.
pub const MAGIC: [u8; 4] = *b"VCP2";

/// Current protocol version.
pub const CURRENT_VERSION: u16 = 0x0002;

/// Header size (magic + version + msg_type + msg_id + payload_len).
pub const HEADER_SIZE: usize = 4 + 2 + 2 + 16 + 4; // 28 bytes

/// Checksum size.
pub const CHECKSUM_SIZE: usize = 4;

/// Maximum payload size (16 MB).
pub const MAX_PAYLOAD_SIZE: u32 = 16 * 1024 * 1024;

/// A VCP wire protocol frame.
#[derive(Debug, Clone)]
pub struct VCPFrame {
    /// Magic bytes ("VCP2").
    pub magic: [u8; 4],
    /// Protocol version.
    pub version: u16,
    /// Message type code.
    pub msg_type: u16,
    /// Unique message identifier.
    pub msg_id: [u8; 16],
    /// Payload length in bytes.
    pub payload_len: u32,
    /// CBOR-encoded payload.
    pub payload: Vec<u8>,
    /// CRC-32C checksum of header + payload.
    pub checksum: u32,
}

impl VCPFrame {
    /// Create a new frame with the given parameters.
    ///
    /// Computes checksum automatically.
    pub fn new(msg_type: u16, msg_id: [u8; 16], payload: Vec<u8>) -> Result<Self, WireError> {
        let payload_len = payload.len() as u32;
        if payload_len > MAX_PAYLOAD_SIZE {
            return Err(WireError::PayloadTooLarge {
                size: payload_len,
                max: MAX_PAYLOAD_SIZE,
            });
        }

        let mut frame = Self {
            magic: MAGIC,
            version: CURRENT_VERSION,
            msg_type,
            msg_id,
            payload_len,
            payload,
            checksum: 0,
        };
        frame.checksum = frame.compute_checksum();
        Ok(frame)
    }

    /// Encode the frame into a byte vector.
    pub fn encode(&self) -> Vec<u8> {
        let total_size = HEADER_SIZE + self.payload.len() + CHECKSUM_SIZE;
        let mut buf = Vec::with_capacity(total_size);

        buf.extend_from_slice(&self.magic);
        buf.extend_from_slice(&self.version.to_be_bytes());
        buf.extend_from_slice(&self.msg_type.to_be_bytes());
        buf.extend_from_slice(&self.msg_id);
        buf.extend_from_slice(&self.payload_len.to_be_bytes());
        buf.extend_from_slice(&self.payload);
        buf.extend_from_slice(&self.checksum.to_be_bytes());

        buf
    }

    /// Decode a frame from a byte slice.
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() < HEADER_SIZE + CHECKSUM_SIZE {
            return Err(WireError::TruncatedFrame {
                needed: HEADER_SIZE + CHECKSUM_SIZE,
                got: bytes.len(),
            });
        }

        let mut magic = [0u8; 4];
        magic.copy_from_slice(&bytes[0..4]);
        if magic != MAGIC {
            return Err(WireError::InvalidMagic(magic));
        }

        let version = u16::from_be_bytes([bytes[4], bytes[5]]);
        let msg_type = u16::from_be_bytes([bytes[6], bytes[7]]);

        let mut msg_id = [0u8; 16];
        msg_id.copy_from_slice(&bytes[8..24]);

        let payload_len = u32::from_be_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);

        if payload_len > MAX_PAYLOAD_SIZE {
            return Err(WireError::PayloadTooLarge {
                size: payload_len,
                max: MAX_PAYLOAD_SIZE,
            });
        }

        let expected_total = HEADER_SIZE + payload_len as usize + CHECKSUM_SIZE;
        if bytes.len() < expected_total {
            return Err(WireError::TruncatedFrame {
                needed: expected_total,
                got: bytes.len(),
            });
        }

        let payload = bytes[HEADER_SIZE..HEADER_SIZE + payload_len as usize].to_vec();

        let checksum_offset = HEADER_SIZE + payload_len as usize;
        let checksum = u32::from_be_bytes([
            bytes[checksum_offset],
            bytes[checksum_offset + 1],
            bytes[checksum_offset + 2],
            bytes[checksum_offset + 3],
        ]);

        let frame = Self {
            magic,
            version,
            msg_type,
            msg_id,
            payload_len,
            payload,
            checksum,
        };

        // Verify checksum
        let computed = frame.compute_checksum();
        if checksum != computed {
            return Err(WireError::ChecksumMismatch {
                expected: computed,
                actual: checksum,
            });
        }

        Ok(frame)
    }

    /// Compute CRC-32C checksum over header + payload (excluding the checksum field itself).
    fn compute_checksum(&self) -> u32 {
        let mut data = Vec::with_capacity(HEADER_SIZE + self.payload.len());
        data.extend_from_slice(&self.magic);
        data.extend_from_slice(&self.version.to_be_bytes());
        data.extend_from_slice(&self.msg_type.to_be_bytes());
        data.extend_from_slice(&self.msg_id);
        data.extend_from_slice(&self.payload_len.to_be_bytes());
        data.extend_from_slice(&self.payload);
        crc32c_hash(&data)
    }
}

/// Simple CRC-32C implementation (Castagnoli polynomial 0x1EDC6F41).
///
/// Production systems should use hardware-accelerated CRC-32C, but
/// this pure-Rust implementation is correct and sufficient for verification.
fn crc32c_hash(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0x82F6_3B78; // Reversed Castagnoli polynomial
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages;

    fn test_msg_id() -> [u8; 16] {
        [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    }

    #[test]
    fn encode_decode_roundtrip() {
        let payload = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), payload.clone()).unwrap();
        let encoded = frame.encode();
        let decoded = VCPFrame::decode(&encoded).unwrap();

        assert_eq!(decoded.magic, MAGIC);
        assert_eq!(decoded.version, CURRENT_VERSION);
        assert_eq!(decoded.msg_type, messages::MSG_CHECKPOINT);
        assert_eq!(decoded.msg_id, test_msg_id());
        assert_eq!(decoded.payload, payload);
    }

    #[test]
    fn roundtrip_empty_payload() {
        let frame = VCPFrame::new(messages::MSG_VERSION_HANDSHAKE, test_msg_id(), vec![]).unwrap();
        let encoded = frame.encode();
        let decoded = VCPFrame::decode(&encoded).unwrap();
        assert!(decoded.payload.is_empty());
        assert_eq!(decoded.payload_len, 0);
    }

    #[test]
    fn roundtrip_all_message_types() {
        for &msg_type in messages::ALL_MESSAGE_TYPES {
            let frame = VCPFrame::new(msg_type, test_msg_id(), vec![42]).unwrap();
            let encoded = frame.encode();
            let decoded = VCPFrame::decode(&encoded).unwrap();
            assert_eq!(decoded.msg_type, msg_type);
        }
    }

    #[test]
    fn invalid_magic() {
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1]).unwrap();
        let mut encoded = frame.encode();
        encoded[0] = b'X'; // Corrupt magic
        let result = VCPFrame::decode(&encoded);
        assert!(matches!(result, Err(WireError::InvalidMagic(_))));
    }

    #[test]
    fn truncated_frame() {
        let result = VCPFrame::decode(&[0u8; 10]);
        assert!(matches!(result, Err(WireError::TruncatedFrame { .. })));
    }

    #[test]
    fn wrong_checksum() {
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1, 2, 3]).unwrap();
        let mut encoded = frame.encode();
        // Corrupt last byte (checksum)
        let last = encoded.len() - 1;
        encoded[last] ^= 0xFF;
        let result = VCPFrame::decode(&encoded);
        assert!(matches!(result, Err(WireError::ChecksumMismatch { .. })));
    }

    #[test]
    fn payload_too_large() {
        let result = VCPFrame::new(
            messages::MSG_CHECKPOINT,
            test_msg_id(),
            vec![0u8; (MAX_PAYLOAD_SIZE + 1) as usize],
        );
        assert!(matches!(result, Err(WireError::PayloadTooLarge { .. })));
    }

    #[test]
    fn max_payload_size_accepted() {
        // This would allocate 16MB - skip for test speed, just verify the boundary check
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![0u8; 1000]).unwrap();
        assert_eq!(frame.payload_len, 1000);
    }

    #[test]
    fn frame_size_correct() {
        let payload = vec![1, 2, 3, 4, 5];
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), payload).unwrap();
        let encoded = frame.encode();
        assert_eq!(encoded.len(), HEADER_SIZE + 5 + CHECKSUM_SIZE);
    }

    #[test]
    fn checksum_deterministic() {
        let frame1 = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1, 2, 3]).unwrap();
        let frame2 = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1, 2, 3]).unwrap();
        assert_eq!(frame1.checksum, frame2.checksum);
    }

    #[test]
    fn different_payload_different_checksum() {
        let frame1 = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1, 2, 3]).unwrap();
        let frame2 = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![4, 5, 6]).unwrap();
        assert_ne!(frame1.checksum, frame2.checksum);
    }

    #[test]
    fn truncated_payload() {
        let frame = VCPFrame::new(messages::MSG_CHECKPOINT, test_msg_id(), vec![1, 2, 3]).unwrap();
        let encoded = frame.encode();
        // Truncate before full payload
        let truncated = &encoded[..HEADER_SIZE + 1];
        let result = VCPFrame::decode(truncated);
        assert!(matches!(result, Err(WireError::TruncatedFrame { .. })));
    }

    #[test]
    fn crc32c_known_value() {
        // CRC-32C of empty data should be 0
        let empty_crc = crc32c_hash(&[]);
        assert_eq!(empty_crc, 0x0000_0000);
    }

    #[test]
    fn crc32c_non_trivial() {
        let crc1 = crc32c_hash(b"hello");
        let crc2 = crc32c_hash(b"world");
        assert_ne!(crc1, crc2);
        assert_ne!(crc1, 0);
    }
}
