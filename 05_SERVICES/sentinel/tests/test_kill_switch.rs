use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

struct KS { flag: Arc<AtomicBool>, hb: Arc<AtomicU64>, timeout_ms: u64 }

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl KS {
    fn new(t: u64) -> Self { Self { flag: Arc::new(AtomicBool::new(true)), hb: Arc::new(AtomicU64::new(0)), timeout_ms: t } }
    fn is_alive(&self) -> bool {
        if self.flag.load(Ordering::Acquire) { return false; }
        let last = self.hb.load(Ordering::Acquire);
        if last == 0 { return false; }
        now_ms().saturating_sub(last) <= self.timeout_ms
    }
    fn release(&self) { self.flag.store(false, Ordering::Release); self.hb.store(now_ms(), Ordering::Release); }
    fn kill(&self) { self.flag.store(true, Ordering::Release); }
    fn heartbeat(&self) { self.hb.store(now_ms(), Ordering::Release); }
}

#[test] fn test_kill_switch_default_killed() { assert!(!KS::new(5000).is_alive()); }
#[test] fn test_kill_switch_alive_after_release() { let k = KS::new(5000); k.release(); assert!(k.is_alive()); }
#[test] fn test_kill_switch_killed_after_kill() { let k = KS::new(5000); k.release(); k.kill(); assert!(!k.is_alive()); }
#[test] fn test_kill_switch_heartbeat_expiry() {
    let k = KS::new(0); k.release();
    std::thread::sleep(std::time::Duration::from_millis(1));
    assert!(!k.is_alive());
}
#[test] fn test_kill_switch_heartbeat_renews() { let k = KS::new(5000); k.release(); k.heartbeat(); assert!(k.is_alive()); }
#[test] fn test_kill_switch_no_heartbeat_dead() { let k = KS::new(5000); k.flag.store(false, Ordering::Release); assert!(!k.is_alive()); }
