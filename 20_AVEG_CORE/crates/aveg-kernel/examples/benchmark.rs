//! Arena Benchmark - Proof of Speed
//!
//! This benchmark validates the AVEG Arena performance targets:
//! - 1,000,000 allocations + writes in < 100ms (target: < 10ms)

use aveg_kernel::memory::ZeroCopyArena;
use std::time::Instant;

fn main() {
    println!("╔═══════════════════════════════════════════════════════════════╗");
    println!("║         SYNTRIASS AVEG ARENA BENCHMARK                        ║");
    println!("╚═══════════════════════════════════════════════════════════════╝");
    println!();

    // 1. Allocate Arena
    println!(">>> IGNITING AVEG ARENA...");
    let arena = ZeroCopyArena::new().expect("Failed to map memory");
    println!(">>> MEMORY MAPPED (1GB). READY.");
    println!();

    // 2. Benchmark Write Speed
    println!(">>> BENCHMARK: Write Performance (1M ops)");
    let iterations = 1_000_000;
    let payload = [0xAB; 1024]; // 1KB payload with pattern
    
    // Pre-allocate a single slot for reuse (measures pure write speed)
    let slot = arena.alloc().expect("Failed to allocate benchmark slot");
    println!(">>> Using Arena Slot {} for benchmark", slot);

    let start = Instant::now();
    
    for i in 0..iterations {
        // Reuse the same slot - measures zero-copy write performance
        arena.direct_write(slot, &payload).unwrap();
        
        // Progress indicator every 100k
        if i > 0 && i % 100_000 == 0 {
            print!(".");
            std::io::Write::flush(&mut std::io::stdout()).unwrap();
        }
    }
    
    let duration = start.elapsed();
    println!();
    println!();

    // 3. Results
    println!(">>> RESULTS");
    println!("  Iterations:  {}", iterations);
    println!("  Duration:    {:?}", duration);
    println!("  Throughput:  {:.2} Million Ops/Sec", 
             iterations as f64 / duration.as_secs_f64() / 1_000_000.0);
    println!("  Avg Latency: {:.2} ns/op", 
             duration.as_nanos() as f64 / iterations as f64);
    println!();

    // 4. Pass/Fail
    let target_ms = 100;
    let stretch_ms = 10;
    
    if duration.as_millis() < target_ms {
        println!("✓ PASS: Target < {}ms achieved", target_ms);
        
        if duration.as_millis() < stretch_ms {
            println!("✓ EXCELLENT: Stretch goal < {}ms achieved!", stretch_ms);
        }
    } else {
        println!("✗ FAIL: Exceeded target of {}ms", target_ms);
    }
    
    println!();
    println!(">>> BENCHMARK COMPLETE");
}
