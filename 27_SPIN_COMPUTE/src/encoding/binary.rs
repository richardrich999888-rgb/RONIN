//! # Binary Encoding
//!
//! Encode bytes as SPIN-256 states.

use crate::core::{SpinState, SpinConfig};

/// Encode bytes as a sequence of SPIN-256 states.
///
/// Each byte becomes one spin-state where:
/// - phase = most significant 4 bits
/// - amplitude = least significant 4 bits (scaled to 0-255)
pub fn encode_bytes(data: &[u8]) -> Vec<SpinState> {
    data.iter()
        .map(|&byte| {
            let phase = (byte >> 4) as u16; // High nibble
            let amplitude = ((byte & 0x0F) as u16) * 17; // Low nibble, scaled to [0, 255]
            SpinState::new(phase, amplitude, SpinConfig::Spin256)
        })
        .collect()
}

/// Decode a sequence of SPIN-256 states back to bytes.
pub fn decode_bytes(states: &[SpinState]) -> Vec<u8> {
    states
        .iter()
        .map(|state| {
            let phase = (state.phase_index() & 0x0F) as u8; // Take low 4 bits
            let amplitude = ((state.amplitude_index() / 17) & 0x0F) as u8; // Unscale
            (phase << 4) | amplitude
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_byte_encoding_roundtrip() {
        let original = b"SPIN Computing";
        let encoded = encode_bytes(original);
        let decoded = decode_bytes(&encoded);

        assert_eq!(&decoded, original);
    }

    #[test]
    fn test_single_byte() {
        let byte = 0xA5; // 10100101
        let encoded = encode_bytes(&[byte]);

        assert_eq!(encoded.len(), 1);

        let phase = encoded[0].phase_index();
        let amplitude = encoded[0].amplitude_index();

        // High nibble (0xA = 10) -> phase
        // Low nibble (0x5 = 5) -> amplitude (scaled)
        assert_eq!(phase, 0xA);
        assert!(amplitude > 0); // Should be non-zero

        let decoded = decode_bytes(&encoded);
        assert_eq!(decoded[0], byte);
    }

    #[test]
    fn test_all_bytes() {
        // Test all possible byte values
        let all_bytes: Vec<u8> = (0..=255).collect();
        let encoded = encode_bytes(&all_bytes);
        let decoded = decode_bytes(&encoded);

        assert_eq!(decoded, all_bytes);
    }
}
