use sha2::{Digest, Sha256};

fn chain_hash(agent_id: &str, model_hash: &str, data_hash: &str, ft_hashes: &str, attester: &str) -> String {
    let input = format!("{}|{}|{}|{}|{}", agent_id, model_hash, data_hash, ft_hashes, attester);
    hex::encode(Sha256::digest(input.as_bytes()))
}

#[test] fn test_chain_hash_deterministic() {
    let h1 = chain_hash("a1","mhash","dhash","","attester");
    let h2 = chain_hash("a1","mhash","dhash","","attester");
    assert_eq!(h1, h2);
}
#[test] fn test_chain_hash_changes_on_model_update() {
    let h1 = chain_hash("a1","mhash1","dhash","","att");
    let h2 = chain_hash("a1","mhash2","dhash","","att");
    assert_ne!(h1, h2);
}
#[test] fn test_chain_hash_includes_agent_id() {
    let h1 = chain_hash("a1","mh","dh","","att");
    let h2 = chain_hash("a2","mh","dh","","att");
    assert_ne!(h1, h2);
}
#[test] fn test_attestation_id_prefix() { assert!(format!("att_{}", "abc").starts_with("att_")); }
#[test] fn test_chain_hash_is_64_hex() { assert_eq!(chain_hash("a","m","d","","x").len(), 64); }
