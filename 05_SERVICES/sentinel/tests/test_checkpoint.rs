use blake3::Hasher;
fn make_int(id: &str, ac: u64, eh: &[u8;32], vc: u64, ts: u64) -> String {
    let mut h = Hasher::new(); h.update(id.as_bytes()); h.update(&ac.to_le_bytes()); h.update(eh); h.update(&vc.to_le_bytes()); h.update(&ts.to_le_bytes()); hex::encode(h.finalize().as_bytes())
}
#[test] fn test_checkpoint_deterministic() { let h=[0xABu8;32]; assert_eq!(make_int("a",100,&h,0,999), make_int("a",100,&h,0,999)); }
#[test] fn test_checkpoint_violation_changes_hash() { let h=[0xABu8;32]; assert_ne!(make_int("a",100,&h,0,999), make_int("a",100,&h,1,999)); }
#[test] fn test_checkpoint_agent_id_changes_hash() { let h=[0xABu8;32]; assert_ne!(make_int("a",100,&h,0,999), make_int("b",100,&h,0,999)); }
#[test] fn test_checkpoint_hash_is_64_hex() { let h=[0xABu8;32]; let i=make_int("a",100,&h,0,999); assert_eq!(i.len(),64); }
