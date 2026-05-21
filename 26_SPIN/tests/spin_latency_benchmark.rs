//! SPIN Latency Benchmark — Real P50/P95/P99 measurements
//!
//! Measures actual query/build latency at multiple data sizes,
//! reports percentiles from raw timings.
//!
//! Run: cargo test --test spin_latency_benchmark -- --nocapture

use spin::spinvq::{SpinVQIndex, VECTOR_DIM};
use std::time::Instant;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Generate a deterministic 768-dim f32 vector from a seed
fn random_vector(seed: usize) -> Vec<f32> {
    let mut v = Vec::with_capacity(VECTOR_DIM);
    for i in 0..VECTOR_DIM {
        let mut hasher = DefaultHasher::new();
        (seed * VECTOR_DIM + i).hash(&mut hasher);
        let h = hasher.finish();
        v.push((h as f64 / u64::MAX as f64 * 2.0 - 1.0) as f32);
    }
    v
}

/// Collect raw timings, return sorted durations in microseconds
fn measure_latencies<F: Fn()>(op: F, iterations: usize) -> Vec<f64> {
    // Warmup
    for _ in 0..3.min(iterations) {
        op();
    }

    let mut latencies = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        op();
        latencies.push(start.elapsed().as_micros() as f64);
    }
    latencies.sort_by(|a, b| a.partial_cmp(b).unwrap());
    latencies
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() { return 0.0; }
    let idx = ((p / 100.0) * (sorted.len() as f64 - 1.0)).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn print_percentiles(label: &str, latencies: &[f64]) {
    let p50 = percentile(latencies, 50.0);
    let p95 = percentile(latencies, 95.0);
    let p99 = percentile(latencies, 99.0);
    let mean = latencies.iter().sum::<f64>() / latencies.len() as f64;
    let min = latencies.first().copied().unwrap_or(0.0);
    let max = latencies.last().copied().unwrap_or(0.0);

    println!("LATENCY_RESULT|{}|samples={}|min={:.1}μs|mean={:.1}μs|p50={:.1}μs|p95={:.1}μs|p99={:.1}μs|max={:.1}μs",
        label, latencies.len(), min, mean, p50, p95, p99, max);
}

#[test]
fn spin_latency_benchmark() {
    println!("\n══════════════════════════════════════════════════════");
    println!("  SPIN LATENCY BENCHMARK — P50/P95/P99");
    println!("══════════════════════════════════════════════════════\n");

    let sizes: Vec<usize> = vec![1_000, 10_000, 100_000];
    let query_vec = random_vector(999999);

    for &size in &sizes {
        println!("--- Data size: {} vectors ({}D each) ---", size, VECTOR_DIM);

        // Measure BUILD latency
        let build_iters = if size >= 100_000 { 3 } else { 10 };
        let build_latencies = measure_latencies(|| {
            let mut idx = SpinVQIndex::new();
            for i in 0..size {
                idx.add(&random_vector(i));
            }
        }, build_iters);
        print_percentiles(&format!("BUILD_{}", size), &build_latencies);

        // Build the index once for query benchmarks
        let mut idx = SpinVQIndex::new();
        for i in 0..size {
            idx.add(&random_vector(i));
        }
        println!("  Index built: {} items, {} bytes, compression: {:.1}x",
            idx.len(), idx.memory_bytes(), idx.compression_ratio());

        // Measure SEARCH_ADC (Asymmetric Distance Computation)
        let query_iters = if size >= 100_000 { 100 } else { 500 };
        let adc_latencies = measure_latencies(|| {
            let _ = idx.search_adc(&query_vec, 10);
        }, query_iters);
        print_percentiles(&format!("SEARCH_ADC_{}", size), &adc_latencies);

        // Measure SEARCH_PHASE_ONLY (fastest)
        let phase_latencies = measure_latencies(|| {
            let _ = idx.search_phase_only(&query_vec, 10);
        }, query_iters);
        print_percentiles(&format!("SEARCH_PHASE_{}", size), &phase_latencies);

        // Measure SEARCH_HIERARCHICAL (best quality)
        let hier_latencies = measure_latencies(|| {
            let _ = idx.search_hierarchical(&query_vec, 10, 4);
        }, query_iters);
        print_percentiles(&format!("SEARCH_HIERARCHICAL_{}", size), &hier_latencies);

        // Measure PHASE_RANGE_SEARCH (pre-filter)
        let range_latencies = measure_latencies(|| {
            let _ = idx.phase_range_search(&query_vec, 30);
        }, query_iters);
        print_percentiles(&format!("RANGE_SEARCH_{}", size), &range_latencies);

        println!();
    }

    // Batch query simulation (simulated concurrency)
    println!("--- Batch Query Latency (simulated concurrency) ---");
    let idx_size = 10_000;
    let mut idx = SpinVQIndex::new();
    for i in 0..idx_size {
        idx.add(&random_vector(i));
    }

    for batch_size in &[1usize, 10, 50, 100] {
        let queries: Vec<Vec<f32>> = (0..*batch_size).map(|i| random_vector(i + 100000)).collect();
        let batch_latencies = measure_latencies(|| {
            for q in &queries {
                let _ = idx.search_adc(q, 10);
            }
        }, 100);
        print_percentiles(&format!("BATCH_{}_QUERIES_10K", batch_size), &batch_latencies);
    }

    println!("\n══════════════════════════════════════════════════════");
    println!("  SPIN LATENCY BENCHMARK COMPLETE");
    println!("══════════════════════════════════════════════════════\n");
}
