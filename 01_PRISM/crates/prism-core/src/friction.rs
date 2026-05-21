use sha2::{Sha256, Digest};

/// Calculates the required PoW difficulty based on file size and threat level.
/// Difficulty is expressed as the number of leading zero bits required.
pub fn calculate_required_friction(file_size_bytes: u64, threat_level: u8) -> u32 {
    let base_difficulty = 10; // Minimum 10 bits
    
    // Scale by file size: log2(file_size) / 2
    let size_factor = if file_size_bytes > 1024 {
        ((file_size_bytes as f64).log2() / 2.0) as u32
    } else {
        0
    };
    
    // Scale by threat level (0-10)
    let threat_factor = (threat_level as u32) * 2;
    
    base_difficulty + size_factor + threat_factor
}

/// Verifies a PoW friction proof.
pub fn verify_friction_proof(media_hash: &[u8], nonce: u64, proof: &[u8], difficulty: u32) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(media_hash);
    hasher.update(&nonce.to_be_bytes());
    let result = hasher.finalize();
    
    if result.as_slice() != proof {
        return false;
    }
    
    // Validate leading zero bits
    let full_bytes = (difficulty / 8) as usize;
    let remaining_bits = difficulty % 8;
    
    for i in 0..full_bytes {
        if result[i] != 0 {
            return false;
        }
    }
    
    if remaining_bits > 0 {
        let mask = 0xFF << (8 - remaining_bits);
        if (result[full_bytes] & mask) != 0 {
            return false;
        }
    }
    
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_friction_verification() {
        let media_hash = b"test_media_hash";
        let difficulty = 8; // 1 leading zero byte
        
        // Find a valid nonce manually for test
        let mut nonce = 0u64;
        let mut proof = vec![];
        loop {
            let mut hasher = Sha256::new();
            hasher.update(media_hash);
            hasher.update(&nonce.to_be_bytes());
            let result = hasher.finalize();
            if result[0] == 0 {
                proof = result.to_vec();
                break;
            }
            nonce += 1;
        }
        
        assert!(verify_friction_proof(media_hash, nonce, &proof, difficulty));
        assert!(!verify_friction_proof(media_hash, nonce + 1, &proof, difficulty));
    }

    #[test]
    fn test_difficulty_scaling() {
        let d1 = calculate_required_friction(100, 0); // 10
        let d2 = calculate_required_friction(1000000, 0); // 10 + (20/2) = 20
        let d3 = calculate_required_friction(100, 5); // 10 + 10 = 20
        
        assert!(d2 > d1);
        assert!(d3 > d1);
    }
}
