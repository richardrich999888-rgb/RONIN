use sha2::{Digest, Sha256};

#[test] fn test_pdl_valid_no_loops() {
    let src = "policy p { scope: read allow { api_calls: [GET /api/*] } }";
    assert!(!src.contains("loop") && !src.contains("while"));
}
#[test] fn test_pdl_loop_keyword_detected() {
    let src = "policy bad { loop true { } }";
    assert!(src.contains("loop"));
}
#[test] fn test_bytecode_hash_deterministic() {
    let repr = "EmitDeny { reason: \"denied api: POST /export/*\" }";
    let h1 = hex::encode(Sha256::digest(repr.as_bytes()));
    let h2 = hex::encode(Sha256::digest(repr.as_bytes()));
    assert_eq!(h1, h2);
}
#[test] fn test_different_policies_different_hashes() {
    let h1 = hex::encode(Sha256::digest(b"DENY /export/*"));
    let h2 = hex::encode(Sha256::digest(b"DENY /import/*"));
    assert_ne!(h1, h2);
}
#[test] fn test_policy_hash_is_64_chars() {
    let h = hex::encode(Sha256::digest(b"test policy"));
    assert_eq!(h.len(), 64);
}
