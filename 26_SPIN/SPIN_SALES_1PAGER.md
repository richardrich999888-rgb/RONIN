# SPIN — Enterprise Sales 1-Pager

**768x Memory Efficiency for Vector Search**

---

## The Problem

Vector search is eating your infrastructure budget:
- **Pinecone/Weaviate:** $70-500+/month for 1M vectors
- **FAISS on-prem:** 3GB RAM per million 768D vectors
- **Edge devices:** Impossible (too much memory)

**Result:** AI applications limited by infrastructure, not intelligence.

---

## The Solution: SPIN

SPIN uses **phase-based representation** instead of floating-point vectors.

| Metric | FAISS | SPIN | Improvement |
|--------|-------|------|-------------|
| Memory/vector | 3,072 bytes | **4 bytes** | **768x** |
| Index build (1M) | 9.7 seconds | **30 ms** | **325x** |
| Edge deployment | ❌ Impossible | ✅ Native | **Only option** |

```rust
use spin::SpinLattice;

// 1 million items in 4 MB (vs 3 GB in FAISS)
let lattice = SpinLattice::new(1_000_000);
```

---

## Where SPIN Dominates

| Use Case | Why SPIN Wins |
|----------|---------------|
| **Edge AI / IoT** | Only option that fits in device memory |
| **Billion-scale search** | 4GB for 1B items (vs 3TB for FAISS) |
| **Real-time streaming** | No index rebuild needed |
| **Phase sensors** | Native format (IMU, RF, etc.) |

---

## Product Options

### 🌱 SPIN Cloud API — $99/month
- 1M vectors included
- REST API (OpenAI-compatible)
- No infrastructure management

### 🏢 SPIN SDK License — $50K+/year
- Unlimited on-premise deployment
- Source code access
- Dedicated support

### 🔬 SPIN IP License — Custom
- For chip manufacturers / OEMs
- FPGA/ASIC implementation rights
- 46 patent claims included

---

## Technical Specs

- **Language:** Rust (WASM-compatible)
- **Throughput:** 54M items/sec
- **Accuracy:** Configurable (phase pre-filter + ADC refinement)
- **Integration:** Drop-in FAISS replacement API

---

## Patent Portfolio

| Family | Claims |
|--------|--------|
| Phase-Based CAM | 10 |
| Sequential Logic | 12 |
| Consensus-Free Coordination | 12 |
| Energy-Bounded Computing | 12 |
| **Total** | **46 claims** |

---

## Contact

📧 naga@syntrasslabs.com  
🌐 kairon.dev  
📍 Hyderabad, India

*© 2026 VANIAN TECHNOLOGIES PRIVATE LIMITED — Patent Pending*
