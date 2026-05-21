//! # Numeric Encoding
//!
//! Encode integers and floats as spin-states.

use crate::core::{SpinState, SpinConfig};

/// Encode a u32 as four SPIN-256 states (one per byte).
pub fn encode_u32(value: u32) -> [SpinState; 4] {
    let bytes = value.to_be_bytes();
    [
        encode_byte(bytes[0]),
        encode_byte(bytes[1]),
        encode_byte(bytes[2]),
        encode_byte(bytes[3]),
    ]
}

/// Decode four SPIN-256 states back to u32.
pub fn decode_u32(states: &[SpinState; 4]) -> u32 {
    let bytes = [
        decode_byte(&states[0]),
        decode_byte(&states[1]),
        decode_byte(&states[2]),
        decode_byte(&states[3]),
    ];
    u32::from_be_bytes(bytes)
}

/// Encode an f64 as eight SPIN-256 states (IEEE 754 representation).
pub fn encode_f64(value: f64) -> [SpinState; 8] {
    let bytes = value.to_be_bytes();
    [
        encode_byte(bytes[0]),
        encode_byte(bytes[1]),
        encode_byte(bytes[2]),
        encode_byte(bytes[3]),
        encode_byte(bytes[4]),
        encode_byte(bytes[5]),
        encode_byte(bytes[6]),
        encode_byte(bytes[7]),
    ]
}

/// Decode eight SPIN-256 states back to f64.
pub fn decode_f64(states: &[SpinState; 8]) -> f64 {
    let bytes = [
        decode_byte(&states[0]),
        decode_byte(&states[1]),
        decode_byte(&states[2]),
        decode_byte(&states[3]),
        decode_byte(&states[4]),
        decode_byte(&states[5]),
        decode_byte(&states[6]),
        decode_byte(&states[7]),
    ];
    f64::from_be_bytes(bytes)
}

// Helper functions

fn encode_byte(byte: u8) -> SpinState {
    let phase = (byte >> 4) as u16;
    let amplitude = ((byte & 0x0F) as u16) * 17;
    SpinState::new(phase, amplitude, SpinConfig::Spin256)
}

fn decode_byte(state: &SpinState) -> u8 {
    let phase = (state.phase_index() & 0x0F) as u8;
    let amplitude = ((state.amplitude_index() / 17) & 0x0F) as u8;
    (phase << 4) | amplitude
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_u32_roundtrip() {
        let original = 0x12345678u32;
        let encoded = encode_u32(original);
        let decoded = decode_u32(&encoded);

        assert_eq!(decoded, original);
    }

    #[test]
    fn test_f64_roundtrip() {
        let original = std::f64::consts::PI;
        let encoded = encode_f64(original);
        let decoded = decode_f64(&encoded);

        assert!((decoded - original).abs() < 1e-10);
    }

    #[test]
    fn test_zero_values() {
        assert_eq!(decode_u32(&encode_u32(0)), 0);
        assert_eq!(decode_f64(&encode_f64(0.0)), 0.0);
    }

    #[test]
    fn test_max_values() {
        assert_eq!(decode_u32(&encode_u32(u32::MAX)), u32::MAX);
    }
}
