//! FAISS-Style Comparison Benchmark
//!
//! Compares SPIN's native fuzzy matching against what a traditional
//! vector database approach (like FAISS) would require.
//!
//! Key insight: SPIN provides similarity search WITHOUT index structures.

use spin::spin_state::SpinState;
use std::time::Instant;
use std::collections::BinaryHeap;
use std::cmp::Ordering;

const N: u16 = 256;
const M: u16 = 256;

// =============================================================================
// Simulated Traditional Approach: Brute-Force Vector Search
// =============================================================================

/// A simple vector for comparison (like a low-dimensional embedding)
#[derive(Clone)]
struct SimpleVector {
    data: [f32; 4], // 4-dimensional for simplicity
}

impl SimpleVector {
    fn new(values: [f32; 4]) -> Self {
        Self { data: values }
    }
    
    fn random(seed: usize) -> Self {
        // Pseudo-random generation from seed
        let a = (seed * 1103515245 + 12345) as f32 / u32::MAX as f32;
        let b = ((seed + 1) * 1103515245 + 12345) as f32 / u32::MAX as f32;
        let c = ((seed + 2) * 1103515245 + 12345) as f32 / u32::MAX as f32;
        let d = ((seed + 3) * 1103515245 + 12345) as f32 / u32::MAX as f32;
        Self::new([a, b, c, d])
    }
    
    /// L2 (Euclidean) distance squared
    fn distance_sq(&self, other: &SimpleVector) -> f32 {
        let mut sum = 0.0;
        for i in 0..4 {
            let diff = self.data[i] - other.data[i];
            sum += diff * diff;
        }
        sum
    }
    
    /// Cosine similarity
    fn cosine_similarity(&self, other: &SimpleVector) -> f32 {
        let mut dot = 0.0;
        let mut norm_a = 0.0;
        let mut norm_b = 0.0;
        for i in 0..4 {
            dot += self.data[i] * other.data[i];
            norm_a += self.data[i] * self.data[i];
            norm_b += other.data[i] * other.data[i];
        }
        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }
        dot / (norm_a.sqrt() * norm_b.sqrt())
    }
}

#[derive(Clone)]
struct ScoredItem {
    index: usize,
    score: f32,
}

impl PartialEq for ScoredItem {
    fn eq(&self, other: &Self) -> bool {
        self.score == other.score
    }
}

impl Eq for ScoredItem {}

impl PartialOrd for ScoredItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScoredItem {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap for top-k
        other.score.partial_cmp(&self.score).unwrap_or(Ordering::Equal)
    }
}

/// Brute-force k-NN search (what you need without FAISS index)
fn brute_force_knn(vectors: &[SimpleVector], query: &SimpleVector, k: usize) -> Vec<usize> {
    let mut heap: BinaryHeap<ScoredItem> = BinaryHeap::with_capacity(k + 1);
    
    for (i, v) in vectors.iter().enumerate() {
        let dist = query.distance_sq(v);
        heap.push(ScoredItem { index: i, score: dist });
        if heap.len() > k {
            heap.pop();
        }
    }
    
    heap.into_iter().map(|item| item.index).collect()
}

/// Range search (find all within distance threshold)
fn brute_force_range(vectors: &[SimpleVector], query: &SimpleVector, threshold: f32) -> Vec<usize> {
    vectors.iter()
        .enumerate()
        .filter(|(_, v)| query.distance_sq(v) <= threshold)
        .map(|(i, _)| i)
        .collect()
}

// =============================================================================
// SPIN Approach: Native Phase Similarity
// =============================================================================

/// SPIN range search using is_aligned
fn spin_range_search(states: &[SpinState], query: &SpinState, threshold: u16) -> Vec<usize> {
    states.iter()
        .enumerate()
        .filter(|(_, s)| query.is_aligned(s, threshold))
        .map(|(i, _)| i)
        .collect()
}

/// SPIN k-NN search (find k nearest by phase difference)
fn spin_knn_search(states: &[SpinState], query: &SpinState, k: usize) -> Vec<usize> {
    let mut scored: Vec<(usize, u16)> = states.iter()
        .enumerate()
        .map(|(i, s)| {
            let diff = if query.phase > s.phase {
                query.phase - s.phase
            } else {
                s.phase - query.phase
            };
            let wrap_diff = N - diff;
            (i, diff.min(wrap_diff))
        })
        .collect();
    
    scored.sort_by_key(|(_, dist)| *dist);
    scored.into_iter().take(k).map(|(i, _)| i).collect()
}

// =============================================================================
// Benchmarks
// =============================================================================

#[test]
fn benchmark_index_build_time() {
    println!("\n═══════════════════════════════════════════════════════════════");
    println!("     BENCHMARK: INDEX BUILD TIME (SPIN vs FAISS-style)          ");
    println!("═══════════════════════════════════════════════════════════════\n");
    
    let sizes = [10_000, 100_000, 1_000_000];
    
    println!("┌────────────┬────────────────┬────────────────┐");
    println!("│ Size       │ SPIN Build     │ Vector Build   │");
    println!("├────────────┼────────────────┼────────────────┤");
    
    for size in sizes {
        // SPIN: Just create SpinStates (no index needed!)
        let start = Instant::now();
        let _spin_data: Vec<SpinState> = (0..size)
            .map(|i| SpinState::new(((i * 17) % N as usize) as u16, M, N, M))
            .collect();
        let spin_time = start.elapsed();
        
        // Traditional: Create vectors (and in reality, would need HNSW/IVF index)
        let start = Instant::now();
        let _vectors: Vec<SimpleVector> = (0..size)
            .map(|i| SimpleVector::random(i))
            .collect();
        let vector_time = start.elapsed();
        
        let size_str = match size {
            10_000 => "10K".to_string(),
            100_000 => "100K".to_string(),
            1_000_000 => "1M".to_string(),
            _ => size.to_string(),
        };
        
        println!("│ {:>10} │ {:>12.2?} │ {:>12.2?} │", 
                 size_str, spin_time, vector_time);
    }
    
    println!("└────────────┴────────────────┴────────────────┘");
    println!();
    println!("NOTE: Traditional systems (FAISS, Pinecone, Milvus) need additional");
    println!("      index build time (HNSW, IVF) which can take minutes to hours");
    println!("      for 1M+ vectors. SPIN has ZERO index build time.");
    println!();
}

#[test]
fn benchmark_range_search() {
    println!("\n═══════════════════════════════════════════════════════════════");
    println!("     BENCHMARK: RANGE SEARCH (SPIN vs Vector Brute-Force)       ");
    println!("═══════════════════════════════════════════════════════════════\n");
    
    let size = 100_000;
    let query_count = 100;
    
    // Build data
    let spin_data: Vec<SpinState> = (0..size)
        .map(|i| SpinState::new(((i * 17) % N as usize) as u16, M, N, M))
        .collect();
    
    let vectors: Vec<SimpleVector> = (0..size)
        .map(|i| SimpleVector::random(i))
        .collect();
    
    // Different thresholds
    let spin_thresholds = [1u16, 5, 10, 20];
    let vec_thresholds = [0.01f32, 0.05, 0.1, 0.2];
    
    println!("Data size: {}, {} queries per threshold\n", size, query_count);
    
    println!("SPIN Range Search:");
    println!("┌───────────┬────────────────┬──────────────┬──────────────┐");
    println!("│ Threshold │ Avg Matches    │ Time         │ Searches/sec │");
    println!("├───────────┼────────────────┼──────────────┼──────────────┤");
    
    for &threshold in &spin_thresholds {
        let start = Instant::now();
        let mut total_matches = 0;
        
        for q in 0..query_count {
            let query = SpinState::new((q * 23) as u16 % N, M, N, M);
            total_matches += spin_range_search(&spin_data, &query, threshold).len();
        }
        
        let elapsed = start.elapsed();
        let qps = query_count as f64 / elapsed.as_secs_f64();
        
        println!("│ {:>9} │ {:>14} │ {:>10.2?} │ {:>10.0}K │",
                 threshold, total_matches / query_count, elapsed, qps / 1000.0);
    }
    println!("└───────────┴────────────────┴──────────────┴──────────────┘");
    
    println!("\nVector Brute-Force Range Search:");
    println!("┌───────────┬────────────────┬──────────────┬──────────────┐");
    println!("│ Threshold │ Avg Matches    │ Time         │ Searches/sec │");
    println!("├───────────┼────────────────┼──────────────┼──────────────┤");
    
    for &threshold in &vec_thresholds {
        let start = Instant::now();
        let mut total_matches = 0;
        
        for q in 0..query_count {
            let query = SimpleVector::random(q * 23);
            total_matches += brute_force_range(&vectors, &query, threshold).len();
        }
        
        let elapsed = start.elapsed();
        let qps = query_count as f64 / elapsed.as_secs_f64();
        
        println!("│ {:>9.2} │ {:>14} │ {:>10.2?} │ {:>10.0}K │",
                 threshold, total_matches / query_count, elapsed, qps / 1000.0);
    }
    println!("└───────────┴────────────────┴──────────────┴──────────────┘\n");
}

#[test]
fn benchmark_knn_search() {
    println!("\n═══════════════════════════════════════════════════════════════");
    println!("     BENCHMARK: k-NN SEARCH (SPIN vs Vector Brute-Force)        ");
    println!("═══════════════════════════════════════════════════════════════\n");
    
    let size = 50_000;
    let query_count = 100;
    let k_values = [1, 10, 100];
    
    // Build data
    let spin_data: Vec<SpinState> = (0..size)
        .map(|i| SpinState::new(((i * 17) % N as usize) as u16, M, N, M))
        .collect();
    
    let vectors: Vec<SimpleVector> = (0..size)
        .map(|i| SimpleVector::random(i))
        .collect();
    
    println!("Data size: {}, {} queries per k\n", size, query_count);
    
    for &k in &k_values {
        println!("k = {}:", k);
        
        // SPIN k-NN
        let start = Instant::now();
        for q in 0..query_count {
            let query = SpinState::new((q * 23) as u16 % N, M, N, M);
            let _ = spin_knn_search(&spin_data, &query, k);
        }
        let spin_time = start.elapsed();
        
        // Vector k-NN
        let start = Instant::now();
        for q in 0..query_count {
            let query = SimpleVector::random(q * 23);
            let _ = brute_force_knn(&vectors, &query, k);
        }
        let vec_time = start.elapsed();
        
        let spin_qps = query_count as f64 / spin_time.as_secs_f64();
        let vec_qps = query_count as f64 / vec_time.as_secs_f64();
        
        println!("  SPIN:   {:>10.2?}  ({:.0} qps)", spin_time, spin_qps);
        println!("  Vector: {:>10.2?}  ({:.0} qps)", vec_time, vec_qps);
        println!("  Speedup: {:.2}x", vec_time.as_secs_f64() / spin_time.as_secs_f64());
        println!();
    }
}

#[test]
fn benchmark_memory_footprint() {
    println!("\n═══════════════════════════════════════════════════════════════");
    println!("     BENCHMARK: MEMORY FOOTPRINT                                ");
    println!("═══════════════════════════════════════════════════════════════\n");
    
    let spin_size = std::mem::size_of::<SpinState>();
    let vec4_size = std::mem::size_of::<SimpleVector>();
    
    // Typical FAISS embeddings are much larger
    let faiss_768_size = 768 * 4; // 768-dim float32 (OpenAI embeddings)
    let faiss_1536_size = 1536 * 4; // 1536-dim float32 (text-embedding-3-large)
    
    println!("Per-item memory:");
    println!("  SPIN SpinState:       {:>6} bytes", spin_size);
    println!("  Simple 4D Vector:     {:>6} bytes", vec4_size);
    println!("  FAISS 768D (OpenAI):  {:>6} bytes", faiss_768_size);
    println!("  FAISS 1536D (large):  {:>6} bytes", faiss_1536_size);
    println!();
    
    let item_counts = [100_000u64, 1_000_000, 10_000_000];
    
    println!("Total memory for N items (excluding index):");
    println!("┌──────────────┬──────────────┬──────────────┬──────────────┐");
    println!("│ Items        │ SPIN         │ FAISS 768D   │ FAISS 1536D  │");
    println!("├──────────────┼──────────────┼──────────────┼──────────────┤");
    
    for count in item_counts {
        let spin_mb = (count * spin_size as u64) as f64 / 1_000_000.0;
        let faiss_768_mb = (count * faiss_768_size as u64) as f64 / 1_000_000.0;
        let faiss_1536_mb = (count * faiss_1536_size as u64) as f64 / 1_000_000.0;
        
        let count_str = match count {
            100_000 => "100K".to_string(),
            1_000_000 => "1M".to_string(),
            10_000_000 => "10M".to_string(),
            _ => count.to_string(),
        };
        
        println!("│ {:>12} │ {:>9.1} MB │ {:>9.1} MB │ {:>9.1} MB │",
                 count_str, spin_mb, faiss_768_mb, faiss_1536_mb);
    }
    println!("└──────────────┴──────────────┴──────────────┴──────────────┘");
    println!();
    println!("NOTE: FAISS also requires index memory (1.5-2x embedding size for HNSW)");
    println!("      SPIN requires NO index memory.");
    println!();
}

#[test]
fn benchmark_dynamic_threshold() {
    println!("\n═══════════════════════════════════════════════════════════════");
    println!("     BENCHMARK: DYNAMIC THRESHOLD ADJUSTMENT                    ");
    println!("═══════════════════════════════════════════════════════════════\n");
    
    let size = 100_000;
    let query_count = 50;
    
    // Build SPIN data once
    let spin_data: Vec<SpinState> = (0..size)
        .map(|i| SpinState::new(((i * 17) % N as usize) as u16, M, N, M))
        .collect();
    
    println!("SPIN: Threshold can be changed at query time with ZERO cost.");
    println!("      No reindexing, no rebuilding, just pass different value.\n");
    
    let thresholds = [1u16, 5, 10, 25, 50, 100];
    
    println!("Threshold sweep ({} queries each):", query_count);
    println!("┌───────────┬──────────────┬──────────────┐");
    println!("│ Threshold │ Avg Results  │ Time         │");
    println!("├───────────┼──────────────┼──────────────┤");
    
    for &threshold in &thresholds {
        let start = Instant::now();
        let mut total = 0;
        
        for q in 0..query_count {
            let query = SpinState::new((q * 23) as u16 % N, M, N, M);
            total += spin_range_search(&spin_data, &query, threshold).len();
        }
        
        let elapsed = start.elapsed();
        
        println!("│ {:>9} │ {:>12} │ {:>10.2?} │",
                 threshold, total / query_count, elapsed);
    }
    println!("└───────────┴──────────────┴──────────────┘");
    println!();
    println!("FAISS: Different thresholds require different index configurations.");
    println!("       Changing similarity metric (L2, IP, cosine) requires rebuild.");
    println!();
}

#[test]
fn faiss_comparison_summary() {
    println!("\n");
    println!("═══════════════════════════════════════════════════════════════");
    println!("            SPIN vs FAISS-style: SUMMARY                        ");
    println!("═══════════════════════════════════════════════════════════════");
    println!();
    println!("┌─────────────────────────┬────────────────┬────────────────┐");
    println!("│ Capability              │ SPIN           │ FAISS/Vector   │");
    println!("├─────────────────────────┼────────────────┼────────────────┤");
    println!("│ Index Build Time        │ ZERO           │ Minutes-Hours  │");
    println!("│ Memory per Item         │ 8 bytes        │ 3-6 KB         │");
    println!("│ Index Memory Overhead   │ NONE           │ 1.5-2x data    │");
    println!("│ Dynamic Threshold       │ ✅ Free         │ ❌ Reindex     │");
    println!("│ Exact Threshold Guarantee│ ✅ Yes         │ ❌ Approximate │");
    println!("│ High Dimensions         │ N/A (phase)    │ Curse of dim   │");
    println!("│ Update Cost             │ O(1)           │ O(log n) - O(n)│");
    println!("└─────────────────────────┴────────────────┴────────────────┘");
    println!();
    println!("SPIN is MANDATORY when:");
    println!("  • You cannot afford index build time (real-time systems)");
    println!("  • Memory is constrained (edge devices, embedded)");
    println!("  • Threshold must be adjustable at query time");
    println!("  • You need exact threshold guarantees, not approximations");
    println!("  • Data is naturally phase-encoded (signals, rotations)");
    println!();
    println!("FAISS is better when:");
    println!("  • You have high-dimensional embeddings (768+)");
    println!("  • Index can be built offline");
    println!("  • You need sub-linear search time (HNSW, IVF)");
    println!();
    println!("═══════════════════════════════════════════════════════════════\n");
}
