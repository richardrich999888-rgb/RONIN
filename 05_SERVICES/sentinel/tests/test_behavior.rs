use sha2::{Digest, Sha256};

fn embedding_hash(e: &[f64; 128]) -> [u8; 32] {
    let b: Vec<u8> = e.iter().flat_map(|f| f.to_le_bytes()).collect();
    Sha256::digest(&b).into()
}
fn cosine_dist(a: &[f64;128], b: &[f64;128]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x,y)| x*y).sum();
    let na = a.iter().map(|x| x*x).sum::<f64>().sqrt();
    let nb = b.iter().map(|x| x*x).sum::<f64>().sqrt();
    if na==0.0||nb==0.0 { return 0.0; }
    1.0 - dot/(na*nb)
}
#[test] fn test_embedding_hash_deterministic() { let e=[0.5f64;128]; assert_eq!(embedding_hash(&e), embedding_hash(&e)); }
#[test] fn test_cosine_identical_zero() { let e=[0.5f64;128]; assert!(cosine_dist(&e,&e).abs()<1e-10); }
#[test] fn test_cosine_orthogonal_one() { let mut a=[0.0f64;128]; let mut b=[0.0f64;128]; a[0]=1.0; b[1]=1.0; assert!((cosine_dist(&a,&b)-1.0).abs()<1e-10); }
#[test] fn test_hash_changes_on_update() { let e1=[0.1f64;128]; let mut e2=[0.1f64;128]; e2[0]=0.9; assert_ne!(embedding_hash(&e1), embedding_hash(&e2)); }
