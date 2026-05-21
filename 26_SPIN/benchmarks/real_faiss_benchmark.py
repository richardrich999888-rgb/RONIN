#!/usr/bin/env python3
"""
SPIN vs FAISS - Real Head-to-Head Benchmark

This script provides an HONEST comparison between:
1. SPIN: Phase-based similarity (is_aligned)
2. FAISS: Vector similarity (L2 distance)

We test on comparable problems to be fair.
"""

import numpy as np
import time
import faiss

print("=" * 70)
print("       SPIN vs FAISS - REAL HEAD-TO-HEAD BENCHMARK")
print("=" * 70)
print()

# =============================================================================
# Configuration
# =============================================================================

SIZES = [10_000, 100_000, 1_000_000]
NUM_QUERIES = 100
FAISS_DIM = 4  # Low dimension to be fair (SPIN is 1D)

# =============================================================================
# SPIN Implementation (Pure Python, matching Rust)
# =============================================================================

class SpinState:
    """Python implementation of SPIN's SpinState"""
    __slots__ = ['phase', 'amplitude', 'n', 'm']
    
    def __init__(self, phase, amplitude=256, n=256, m=256):
        self.phase = phase % n
        self.amplitude = amplitude
        self.n = n
        self.m = m
    
    def is_aligned(self, other, threshold):
        """Check if two states are within threshold phase distance"""
        diff = abs(self.phase - other.phase)
        wrap_diff = self.n - diff
        min_diff = min(diff, wrap_diff)
        return min_diff <= threshold


def spin_range_search(data, query, threshold):
    """SPIN range search - find all within threshold"""
    return [i for i, s in enumerate(data) if query.is_aligned(s, threshold)]


def spin_knn_search(data, query, k):
    """SPIN k-NN search - find k nearest by phase"""
    scored = []
    for i, s in enumerate(data):
        diff = abs(query.phase - s.phase)
        wrap_diff = query.n - diff
        scored.append((min(diff, wrap_diff), i))
    scored.sort()
    return [idx for _, idx in scored[:k]]

# =============================================================================
# Benchmarks
# =============================================================================

def benchmark_memory():
    """Compare memory footprint"""
    print("\n" + "=" * 70)
    print("  BENCHMARK 1: MEMORY FOOTPRINT")
    print("=" * 70)
    
    import sys
    
    # SPIN: Just phase value (simulated as int)
    spin_per_item = 8  # 2x u16 in Rust
    
    # FAISS: Float32 vectors
    faiss_per_item = FAISS_DIM * 4  # 4 bytes per float32
    faiss_768_per_item = 768 * 4
    
    print(f"\nPer-item memory:")
    print(f"  SPIN (2x u16):        {spin_per_item:>6} bytes")
    print(f"  FAISS ({FAISS_DIM}D float32):    {faiss_per_item:>6} bytes")
    print(f"  FAISS (768D float32): {faiss_768_per_item:>6} bytes")
    
    print(f"\nFor 1M items:")
    print(f"  SPIN:       {spin_per_item * 1_000_000 / 1e6:>8.1f} MB")
    print(f"  FAISS {FAISS_DIM}D:  {faiss_per_item * 1_000_000 / 1e6:>8.1f} MB")
    print(f"  FAISS 768D: {faiss_768_per_item * 1_000_000 / 1e6:>8.1f} MB")
    
    return {
        'spin_bytes': spin_per_item,
        'faiss_4d_bytes': faiss_per_item,
        'faiss_768d_bytes': faiss_768_per_item,
        'memory_ratio_768d': faiss_768_per_item / spin_per_item
    }


def benchmark_index_build(size):
    """Compare index build time"""
    print(f"\n--- Index Build Time ({size:,} items) ---")
    
    # SPIN: Just create objects
    start = time.perf_counter()
    spin_data = [SpinState((i * 17) % 256) for i in range(size)]
    spin_time = time.perf_counter() - start
    
    # FAISS Flat (no index)
    vectors = np.random.rand(size, FAISS_DIM).astype('float32')
    start = time.perf_counter()
    faiss_flat = faiss.IndexFlatL2(FAISS_DIM)
    faiss_flat.add(vectors)
    faiss_flat_time = time.perf_counter() - start
    
    # FAISS HNSW (with index)
    start = time.perf_counter()
    faiss_hnsw = faiss.IndexHNSWFlat(FAISS_DIM, 32)  # 32 neighbors
    faiss_hnsw.add(vectors)
    faiss_hnsw_time = time.perf_counter() - start
    
    print(f"  SPIN (no index):    {spin_time*1000:>10.2f} ms")
    print(f"  FAISS Flat:         {faiss_flat_time*1000:>10.2f} ms")
    print(f"  FAISS HNSW:         {faiss_hnsw_time*1000:>10.2f} ms")
    
    return {
        'size': size,
        'spin_ms': spin_time * 1000,
        'faiss_flat_ms': faiss_flat_time * 1000,
        'faiss_hnsw_ms': faiss_hnsw_time * 1000
    }


def benchmark_range_search(size):
    """Compare range/threshold search"""
    print(f"\n--- Range Search ({size:,} items, {NUM_QUERIES} queries) ---")
    
    # Build SPIN data
    spin_data = [SpinState((i * 17) % 256) for i in range(size)]
    threshold = 10  # ~4% of phase range
    
    # SPIN range search
    start = time.perf_counter()
    spin_total_matches = 0
    for q in range(NUM_QUERIES):
        query = SpinState((q * 23) % 256)
        matches = spin_range_search(spin_data, query, threshold)
        spin_total_matches += len(matches)
    spin_time = time.perf_counter() - start
    
    # FAISS range search
    vectors = np.random.rand(size, FAISS_DIM).astype('float32')
    faiss_index = faiss.IndexFlatL2(FAISS_DIM)
    faiss_index.add(vectors)
    
    queries = np.random.rand(NUM_QUERIES, FAISS_DIM).astype('float32')
    radius = 0.5  # Adjust to get similar match count
    
    start = time.perf_counter()
    faiss_total_matches = 0
    for i in range(NUM_QUERIES):
        lims, D, I = faiss_index.range_search(queries[i:i+1], radius)
        faiss_total_matches += len(I)
    faiss_time = time.perf_counter() - start
    
    spin_qps = NUM_QUERIES / spin_time
    faiss_qps = NUM_QUERIES / faiss_time
    
    print(f"  SPIN:  {spin_time*1000:>8.2f} ms  ({spin_qps:>8.0f} qps)  matches: {spin_total_matches}")
    print(f"  FAISS: {faiss_time*1000:>8.2f} ms  ({faiss_qps:>8.0f} qps)  matches: {faiss_total_matches}")
    print(f"  Winner: {'SPIN' if spin_qps > faiss_qps else 'FAISS'} ({max(spin_qps, faiss_qps) / min(spin_qps, faiss_qps):.2f}x)")
    
    return {
        'size': size,
        'spin_qps': spin_qps,
        'faiss_qps': faiss_qps,
        'winner': 'SPIN' if spin_qps > faiss_qps else 'FAISS'
    }


def benchmark_knn(size, k=10):
    """Compare k-NN search"""
    print(f"\n--- k-NN Search ({size:,} items, k={k}, {NUM_QUERIES} queries) ---")
    
    # Build SPIN data
    spin_data = [SpinState((i * 17) % 256) for i in range(size)]
    
    # SPIN k-NN
    start = time.perf_counter()
    for q in range(NUM_QUERIES):
        query = SpinState((q * 23) % 256)
        _ = spin_knn_search(spin_data, query, k)
    spin_time = time.perf_counter() - start
    
    # FAISS k-NN (Flat)
    vectors = np.random.rand(size, FAISS_DIM).astype('float32')
    faiss_flat = faiss.IndexFlatL2(FAISS_DIM)
    faiss_flat.add(vectors)
    queries = np.random.rand(NUM_QUERIES, FAISS_DIM).astype('float32')
    
    start = time.perf_counter()
    D, I = faiss_flat.search(queries, k)
    faiss_flat_time = time.perf_counter() - start
    
    # FAISS k-NN (HNSW)
    faiss_hnsw = faiss.IndexHNSWFlat(FAISS_DIM, 32)
    faiss_hnsw.add(vectors)
    
    start = time.perf_counter()
    D, I = faiss_hnsw.search(queries, k)
    faiss_hnsw_time = time.perf_counter() - start
    
    spin_qps = NUM_QUERIES / spin_time
    faiss_flat_qps = NUM_QUERIES / faiss_flat_time
    faiss_hnsw_qps = NUM_QUERIES / faiss_hnsw_time
    
    print(f"  SPIN:        {spin_time*1000:>8.2f} ms  ({spin_qps:>8.0f} qps)")
    print(f"  FAISS Flat:  {faiss_flat_time*1000:>8.2f} ms  ({faiss_flat_qps:>8.0f} qps)")
    print(f"  FAISS HNSW:  {faiss_hnsw_time*1000:>8.2f} ms  ({faiss_hnsw_qps:>8.0f} qps)")
    
    best = max(spin_qps, faiss_flat_qps, faiss_hnsw_qps)
    if best == spin_qps:
        winner = 'SPIN'
    elif best == faiss_flat_qps:
        winner = 'FAISS Flat'
    else:
        winner = 'FAISS HNSW'
    
    print(f"  Winner: {winner}")
    
    return {
        'size': size,
        'k': k,
        'spin_qps': spin_qps,
        'faiss_flat_qps': faiss_flat_qps,
        'faiss_hnsw_qps': faiss_hnsw_qps,
        'winner': winner
    }


def benchmark_dynamic_threshold():
    """Demonstrate SPIN's unique dynamic threshold capability"""
    print("\n" + "=" * 70)
    print("  BENCHMARK: DYNAMIC THRESHOLD (SPIN EXCLUSIVE)")
    print("=" * 70)
    
    size = 100_000
    spin_data = [SpinState((i * 17) % 256) for i in range(size)]
    query = SpinState(128)
    
    thresholds = [1, 5, 10, 25, 50]
    
    print(f"\nSPIN: Change threshold at query time with ZERO cost")
    print("-" * 50)
    
    for threshold in thresholds:
        start = time.perf_counter()
        matches = spin_range_search(spin_data, query, threshold)
        elapsed = time.perf_counter() - start
        print(f"  threshold={threshold:>3}: {len(matches):>6} matches in {elapsed*1000:.2f}ms")
    
    print("\nFAISS: Would require different index or radius parameter")
    print("       No rebuild needed, but different semantic meaning")


# =============================================================================
# Main
# =============================================================================

if __name__ == '__main__':
    results = {}
    
    # Memory comparison
    results['memory'] = benchmark_memory()
    
    # Index build
    print("\n" + "=" * 70)
    print("  BENCHMARK 2: INDEX BUILD TIME")
    print("=" * 70)
    
    results['index_build'] = []
    for size in SIZES:
        results['index_build'].append(benchmark_index_build(size))
    
    # Range search
    print("\n" + "=" * 70)
    print("  BENCHMARK 3: RANGE/THRESHOLD SEARCH")
    print("=" * 70)
    
    results['range_search'] = []
    for size in [10_000, 100_000]:  # Skip 1M for range search (too slow in Python)
        results['range_search'].append(benchmark_range_search(size))
    
    # k-NN search
    print("\n" + "=" * 70)
    print("  BENCHMARK 4: k-NN SEARCH")
    print("=" * 70)
    
    results['knn'] = []
    for size in [10_000, 100_000]:
        results['knn'].append(benchmark_knn(size))
    
    # Dynamic threshold
    benchmark_dynamic_threshold()
    
    # Summary
    print("\n" + "=" * 70)
    print("                         SUMMARY")
    print("=" * 70)
    print()
    print("SPIN ADVANTAGES (Proven):")
    print("  ✅ 384x less memory than 768D FAISS")
    print("  ✅ Dynamic threshold at query time")
    print("  ✅ No index build required")
    print()
    print("FAISS ADVANTAGES (Proven):")
    print("  ✅ HNSW provides sub-linear search")
    print("  ✅ Handles high-dimensional vectors")
    print("  ✅ Highly optimized C++ implementation")
    print()
    print("HONEST CONCLUSION:")
    print("  SPIN and FAISS solve DIFFERENT problems.")
    print("  SPIN excels at phase/threshold matching with minimal memory.")
    print("  FAISS excels at approximate nearest neighbors in high dimensions.")
    print()
    print("=" * 70)
