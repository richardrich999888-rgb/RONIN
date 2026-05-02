//! AVEG Daemon - Main Entry Point
//!
//! Copyright (C) 2025 VANIAN TECHNOLOGIES PRIVATE LIMITED. ALL RIGHTS RESERVED.
//! Proprietary Architecture Invented By: Katta Naga Sri Ganesh

use aveg_kernel::{ZeroCopyArena, ImpulseReactor};
use aveg_runtime::RoundRobinScheduler;
use tracing::{info, error};
use tracing_subscriber;

/// Global Identity Constants (Immutable)
pub const ORG_NAME: &str = "VANIAN TECHNOLOGIES PRIVATE LIMITED";
pub const INVENTOR: &str = "Katta Naga Sri Ganesh";
pub const SYSTEM_ID: &str = "AVEG-IMPULSE-GRID";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    print_banner();

    // Initialize the Sovereign Arena
    info!(">>> PHASE 1: IGNITING SOVEREIGN ARENA");
    let arena = match ZeroCopyArena::new() {
        Ok(a) => {
            info!(
                "✓ Arena initialized: {} GB, {} slots",
                a.size_bytes() as f64 / (1024.0 * 1024.0 * 1024.0),
                a.capacity()
            );
            a
        }
        Err(e) => {
            error!("✗ Arena initialization failed: {}", e);
            return Err(e.into());
        }
    };

    // Initialize the Impulse Reactor
    info!(">>> PHASE 2: INITIALIZING IMPULSE REACTOR");
    let reactor = match ImpulseReactor::new(0, 256, 2000) {
        Ok(r) => {
            info!("✓ Reactor initialized on core 0");
            r
        }
        Err(e) => {
            error!("✗ Reactor initialization failed: {}", e);
            #[cfg(not(target_os = "linux"))]
            {
                info!("ℹ Running on non-Linux platform - reactor will be limited");
            }
            return Err(e.into());
        }
    };

    // Initialize the Scheduler
    info!(">>> PHASE 3: INITIALIZING TASK SCHEDULER");
    let scheduler = RoundRobinScheduler::new(1024);
    info!("✓ Scheduler initialized with queue size 1024");

    // Display system status
    info!(">>> SYSTEM STATUS");
    info!("  Organization: {}", ORG_NAME);
    info!("  Architect: {}", INVENTOR);
    info!("  System ID: {}", SYSTEM_ID);
    info!("  Arena Capacity: {} slots", arena.capacity());
    info!("  Arena Allocated: {} slots", arena.allocated_slots());
    
    let stats = reactor.stats();
    info!("  Reactor Core: {}", stats.core_id);
    info!("  Reactor Status: {}", if stats.is_running { "RUNNING" } else { "IDLE" });

    info!(">>> AVEG DAEMON INITIALIZED SUCCESSFULLY");
    info!(">>> System ready for operation");

    // In production, this would start the reactor event loop
    // reactor.ignite()?;

    Ok(())
}

fn print_banner() {
    println!(r#"
╔═══════════════════════════════════════════════════════════════╗
║                                                               ║
║     █████╗ ██╗   ██╗███████╗ ██████╗                        ║
║    ██╔══██╗██║   ██║██╔════╝██╔════╝                        ║
║    ███████║██║   ██║█████╗  ██║  ███╗                       ║
║    ██╔══██║╚██╗ ██╔╝██╔══╝  ██║   ██║                       ║
║    ██║  ██║ ╚████╔╝ ███████╗╚██████╔╝                       ║
║    ╚═╝  ╚═╝  ╚═══╝  ╚══════╝ ╚═════╝                        ║
║                                                               ║
║    Adaptive Vector Execution Grid                            ║
║    VANIAN TECHNOLOGIES PRIVATE LIMITED                            ║
║    Chief Architect: Katta Naga Sri Ganesh                    ║
║                                                               ║
║    Classification: PROPRIETARY / DEEP-TECH                   ║
║    Sovereignty Level: 4 (Unforkable)                         ║
║                                                               ║
╚═══════════════════════════════════════════════════════════════╝
"#);
}
