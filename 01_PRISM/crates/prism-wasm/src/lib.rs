use wasm_bindgen::prelude::*;
use sha2::{Sha256, Digest};

#[wasm_bindgen]
pub struct FrictionProof {
    nonce: u64,
    proof: Vec<u8>,
}

#[wasm_bindgen]
impl FrictionProof {
    #[wasm_bindgen(getter)]
    pub fn nonce(&self) -> u64 {
        self.nonce
    }

    #[wasm_bindgen(getter)]
    pub fn proof(&self) -> Vec<u8> {
        self.proof.clone()
    }
}

#[wasm_bindgen]
pub fn generate_friction_proof(media_hash: &[u8], difficulty: u32) -> FrictionProof {
    let mut nonce: u64 = 0;
    let remaining_bits = difficulty % 8;
    
    loop {
        let mut hasher = Sha256::new();
        hasher.update(media_hash);
        hasher.update(&nonce.to_be_bytes());
        let result = hasher.finalize();
        
        let mut valid = true;
        // Check full bytes
        for i in 0..(difficulty / 8) as usize {
            if result[i] != 0 {
                valid = false;
                break;
            }
        }
        
        if valid && remaining_bits > 0 {
            let mask = 0xFF << (8 - remaining_bits);
            if (result[(difficulty / 8) as usize] & mask) != 0 {
                valid = false;
            }
        }
        
        if valid {
            return FrictionProof {
                nonce,
                proof: result.to_vec(),
            };
        }
        
        nonce += 1;
        
        // Safety break for very high difficulties (not expected in normal browser use)
        if nonce == u64::MAX {
            break;
        }
    }
    
    FrictionProof {
        nonce: 0,
        proof: vec![],
    }
}
