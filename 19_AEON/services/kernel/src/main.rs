//! AEON kernel binary — reads AeonEvent JSON lines from stdin,
//! applies deterministic transitions via apply_event, emits KernelOutput to stdout.
//! No network; event-driven only. Policy: always approve for demo (replace with real policy).

use aeon_events::AeonEvent;
use aeon_kernel::{apply_event, KernelOutputEvent, KernelStore, PolicyApproval};
use std::io::{self, BufRead, Write};

struct AlwaysApprove;
impl PolicyApproval for AlwaysApprove {
    fn is_approved(&self, _: &aeon_kernel::Decision) -> bool {
        true
    }
}

fn main() -> io::Result<()> {
    let policy = AlwaysApprove;
    let mut store = KernelStore::new();
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines().filter_map(|l| l.ok()) {
        let event: AeonEvent = match serde_json::from_str(&line) {
            Ok(e) => e,
            _ => continue,
        };
        let out = match apply_event(&mut store, &policy, &event) {
            Ok(o) => o,
            _ => continue,
        };
        for ev in out.events {
            let json = match &ev {
                KernelOutputEvent::StateChanged { metadata, payload } => serde_json::json!({
                    "type": "STATE_CHANGED",
                    "metadata": metadata,
                    "payload": payload,
                }),
                KernelOutputEvent::ExecutionEligible { metadata, payload } => serde_json::json!({
                    "type": "EXECUTION_ELIGIBLE",
                    "metadata": metadata,
                    "payload": payload,
                }),
            };
            let _ = writeln!(&mut stdout, "{}", json);
        }
    }
    Ok(())
}
