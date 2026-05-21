//! Criterion benchmarks for AVEG ZeroCopyArena
//!
//! Measures the performance of:
//! - Slot allocation (atomic operations)
//! - Direct memory writes (memcpy to arena)
//! - Zero-copy views (slice creation without copying)

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId, Throughput};
use aveg_kernel::memory::ZeroCopyArena;

/// Benchmark raw slot allocation (atomic fetch_add)
fn bench_slot_allocation(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_alloc");
    
    // Single allocation
    group.bench_function("single_slot", |b| {
        let arena = ZeroCopyArena::with_size(64 * 1024 * 1024).expect("arena");
        b.iter(|| {
            arena.reset();
            black_box(arena.alloc())
        })
    });
    
    // Batch allocation
    for count in [100, 1000, 10000] {
        group.throughput(Throughput::Elements(count as u64));
        group.bench_with_input(BenchmarkId::new("batch", count), &count, |b, &count| {
            let arena = ZeroCopyArena::with_size(128 * 1024 * 1024).expect("arena");
            b.iter(|| {
                arena.reset();
                for _ in 0..count {
                    black_box(arena.alloc().ok());
                }
            })
        });
    }
    
    group.finish();
}

/// Benchmark direct write to arena (memcpy performance)
fn bench_direct_write(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_write");
    
    for size in [64, 256, 1024, 4096] {
        let data = vec![0xABu8; size];
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::new("size", size), &data, |b, data| {
            let arena = ZeroCopyArena::with_size(64 * 1024 * 1024).expect("arena");
            let slot = arena.alloc().expect("slot");
            b.iter(|| {
                black_box(arena.direct_write(slot, data).ok())
            })
        });
    }
    
    group.finish();
}

/// Benchmark zero-copy view (slice creation without data copy)
fn bench_zero_copy_view(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_view");
    
    group.bench_function("get_view", |b| {
        let arena = ZeroCopyArena::with_size(64 * 1024 * 1024).expect("arena");
        let slot = arena.alloc().expect("slot");
        let data = vec![0xABu8; 1024];
        arena.direct_write(slot, &data).expect("write");
        
        b.iter(|| {
            black_box(arena.get_view(slot).ok())
        })
    });
    
    group.finish();
}

/// Benchmark full round-trip: alloc -> write -> read
fn bench_roundtrip(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_roundtrip");
    
    for size in [64, 256, 1024] {
        let data = vec![0xABu8; size];
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::new("size", size), &data, |b, data| {
            let arena = ZeroCopyArena::with_size(64 * 1024 * 1024).expect("arena");
            b.iter(|| {
                arena.reset();
                let slot = arena.alloc().expect("slot");
                arena.direct_write(slot, data).expect("write");
                let view = arena.get_view(slot).expect("view");
                black_box(view.len())
            })
        });
    }
    
    group.finish();
}

/// Throughput benchmark: sustained memory operations per second
fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("arena_throughput");
    
    // 10,000 operations
    let ops = 10000;
    let data = vec![0xABu8; 256];
    
    group.throughput(Throughput::Elements(ops as u64));
    group.bench_function("ops_10k", |b| {
        let arena = ZeroCopyArena::with_size(256 * 1024 * 1024).expect("arena");
        b.iter(|| {
            arena.reset();
            for _ in 0..ops {
                let slot = arena.alloc().expect("slot");
                arena.direct_write(slot, &data).expect("write");
                let view = arena.get_view(slot).expect("view");
                black_box(view.len());
            }
        })
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_slot_allocation,
    bench_direct_write,
    bench_zero_copy_view,
    bench_roundtrip,
    bench_throughput,
);

criterion_main!(benches);
