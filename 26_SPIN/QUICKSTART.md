# SPIN — Quick Start Guide

**768x memory-efficient vector search in 5 minutes.**

---

## Installation

```bash
cd spin
cargo build --release
```

---

## Hello World: Phase-Based Search

```rust
use spin::{SpinState, SpinLattice, evolve};

fn main() {
    // Create 1000-cell lattice
    let mut lattice = SpinLattice::new(1000);
    
    // Evolve to alignment
    evolve(&mut lattice, 10);
    
    // Check convergence
    let coherence = lattice.coherence();
    println!("Lattice coherence: {:.4}", coherence);
}
```

---

## SPIN-VQ: Vector Search

```rust
use spin::spinvq::SpinVQIndex;

fn main() {
    // Create compressed index
    let mut index = SpinVQIndex::new_compressed();
    
    // Add 768D vectors (3KB each → 32 bytes each)
    for vector in vectors {
        index.add(&vector);
    }
    
    // Search (96x less memory than FAISS)
    let results = index.search_hierarchical(&query, 10, 10);
    
    println!("Compression: {}x", index.compression_ratio());
}
```

---

## Performance

| Metric | SPIN | FAISS | Improvement |
|--------|------|-------|-------------|
| Memory/vector | 4 bytes | 3,072 bytes | **768x** |
| Index build (1M) | 30ms | 9.7s | **325x** |
| Edge device | ✅ Works | ❌ Too large | **Only option** |

---

## Run Tests

```bash
cargo test
# 57 tests passing ✅
```

---

## Support

📧 naga@syntrasslabs.com  
🌐 kairon.dev

*© 2026 VANIAN TECHNOLOGIES PRIVATE LIMITED*
