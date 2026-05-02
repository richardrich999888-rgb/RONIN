# KAIRON TRUST PIPELINE — Complete Component Registry

**Total:** 1,238 files | 53 MB | 84,705 Rust + 9,754 Python + 983 TypeScript LOC

---

## Architecture

```
  CONTENT IN                    AGENT ACTION IN
      │                              │
      ▼                              ▼
 ┌─────────┐                  ┌───────────┐
 │ 01_PRISM │ AI Detection     │ 02_AIP    │ Agent Identity
 └────┬─────┘                  └─────┬─────┘
      │                              │
      ▼                              ▼
 ┌─────────┐   ┌──────────┐   ┌───────────┐
 │ PCE     │──▶│ 05_CCVL  │◀──│ 14_SENTI- │ Policy Enforcement
 │(in 05)  │   │(in 05)   │   │    NEL    │
 └─────────┘   └────┬─────┘   └─────┬─────┘
                     │               │
                     ▼               ▼
              ┌──────────┐   ┌───────────┐
              │ VCP      │   │ COMPASS   │ Drift Detection
              │(in 05)   │   │(in 05)    │
              └────┬─────┘   └───────────┘
                   │
                   ▼
              ┌──────────┐   ┌───────────┐
              │ CHRONO   │   │ BEACON    │ Escalation
              │(in 05)   │   │(in 05)    │
              └────┬─────┘   └───────────┘
                   │
                   ▼
              ┌──────────┐
              │ KVS      │ Independent 3rd-Party Verification
              │(in 05)   │
              └──────────┘
```

---

## Component Directory

### 01_PRISM — AI Content Detection Engine (111 files, 1.2 MB)
**What:** Multi-model ensemble for detecting AI-generated content.
- CAPE (Contextual Authorship Pattern Engine)
- EACD (Ensemble Adversarial Content Detector)
- MPCV (Multi-Pass Confidence Validator)
- NECA (Non-Equilibrium Content Analyzer — thermodynamic entropy)

**Market:** Content Authenticity ($16B)

---

### 02_AIP — Agent Identity Protocol (31 files, 384 KB)
**What:** Cryptographic identity for AI agents. The "passport" for every autonomous entity.
- `aip-core` — Identity creation, validation, lifecycle state machine
- `aip-crypto` — Ed25519 + PQC (ML-DSA) signing
- `aip-types` — Shared type definitions
- `aip-cli` — Command-line identity management
- `aip-test` / `aip-real-tests` — 197 test functions

**Patent Mechanisms:**
- **NM-A1:** Capability Attenuation (lattice MEET operation)
- **NM-A2:** Delegation Chain (depth-limited, hash-chained)
- **NM-A3:** Cascade Revocation (BFS walk, O(1) lookup)
- **NM-A4:** Scoped Audit Binding (delegation context in hash chain)

**Market:** Non-Human Identity ($21B)

---

### 03_AI_QBFT — Byzantine Fault-Tolerant Consensus (60 files, 580 KB)
**What:** Distributed consensus for multi-agent coordination. Ensures agents agree on shared state even when some agents are malicious or faulty.
- QBFT (Quorum-Based Fault Tolerance) protocol
- Deterministic leader election
- Multi-node simulation framework

**Market:** Defense Autonomy ($150B+)

---

### 04_VCP — Verifiable Compute Protocol (183 files, 1.8 MB)
**What:** Cryptographic proofs that a computation was performed correctly.
- Proof generation (SHA-256 hash chains)
- Chain verification
- ZKML integration pathway

**Market:** AI Governance ($11B)

---

### 05_SERVICES — 21 Rust Microservices (255 files, 9.9 MB)
**What:** The runtime trust pipeline. Every service is a standalone Axum HTTP server.

| # | Service | Port | Role |
|---|---------|------|------|
| 1 | **gateway** | 8080 | Pipeline orchestrator — routes content through all services |
| 2 | **prism** | 8081 | AI detection HTTP wrapper |
| 3 | **aip** | 8082 | Identity HTTP wrapper |
| 4 | **ccvl** | 8083 | Trust scoring (tri-state verdict + fusion) |
| 5 | **vcp** | 8084 | Proof generation |
| 6 | **chrono** | 8085 | Immutable audit log (SHA3-256 hash chain) |
| 7 | **kvs** | 8088 | Independent 3rd-party verification |
| 8 | **pce** | 8086 | Provenance & Content Evidence (C2PA, watermark, temporal) |
| 9 | **sentinel** | 8090 | Policy VM (23 opcodes, fail-closed) |
| 10 | **compass** | 8093 | Behavioral drift detection (CUSUM + Page-Hinkley + Cosine) |
| 11 | **beacon** | 8096 | Escalation & deadman timeouts |
| 12 | **pact** | 8091 | Multi-agent negotiation |
| 13 | **ledger** | 8092 | Economic stake-slash-settle |
| 14 | **arbiter** | 8094 | Policy reconciliation |
| 15 | **rewind** | 8095 | Rollback (compensating transactions) |
| 16 | **cradle** | 8097 | Agent lifecycle management |
| 17 | **lineage** | 8098 | Model provenance chain |
| 18 | **hive** | 8099 | Swarm monitoring (HyperLogLog) |
| 19 | **eee** | — | Entropy estimation engine |
| 20 | **neca** | — | Non-equilibrium content analysis |
| 21 | **policy** | — | Policy definition library |

**Market:** All 6 markets ($27B+)

---

### 06_CONTRACTS — Shared Type Definitions (4 files, 40 KB)
- `types.rs` — Rust type definitions shared across all services
- `types.py` — Python type definitions for SDK
- `kts_v1.schema.json` — KTS v1 JSON schema
- `Cargo.toml` — Crate configuration

---

### 07_KTS_VERIFY — Standalone Verification Library (3 files, 24 KB)
**What:** Rust library that any third party can use to verify KTS v1 artifacts offline. Zero dependencies on KAIRON infrastructure.

---

### 08_SDK — JavaScript/TypeScript SDK (3 files, 24 KB)
**What:** Client SDK for integrating with the trust pipeline from Node.js or browser.

---

### 09_TOOLS — Offline Verification (1 file, 8 KB)
- `verify_offline.py` — Python script for offline artifact verification

---

### 11_DOCS — Protocol Specifications (8 files, 68 KB)
- `AIP_v2_IDF_complete.md` — Full AIP v2 specification (NM-A1 through NM-A4)
- `openapi.yaml` — Gateway API specification
- KTS protocol documentation

---

### 12_PILOT_KIT — Enterprise Dashboard (15 files, 256 KB)
**What:** The visual control plane. 4-tab dashboard with real-time simulation:
- Trust Pipeline tab
- Agent Governance tab
- Audit Explorer tab
- Compliance tab

---

### 13_KAIRON_VERIFY — Public Verification Site (20 files, 244 KB)
**What:** Public-facing website where anyone can paste a KTS proof and verify it.

---

### 14_SENTINEL_STANDALONE — Policy Engine (10 files, 96 KB)
**What:** Standalone Sentinel deployment for environments that need policy enforcement without the full pipeline.

---

### 15_COMPLIANCE — Regulatory Mapping (12 files, 68 KB)
**What:** EU AI Act, RBI FREE-AI, SEBI, and DPDP Act compliance report templates.

---

### 16_SOVEREIGN — Air-Gapped Deployment (520 files, 38 MB)
**What:** Complete containerized deployment for defense/government environments. Includes all dependencies for offline operation.

---

## How Components Map to Products

| Product | Components Used |
|---------|----------------|
| **KAIRON Trust Stamp** (Content) | 01_PRISM + 05_CCVL + 05_PCE + 05_VCP + 05_KVS |
| **KAIRON Audit Chain** (Identity) | 02_AIP + 05_CHRONO + 07_KTS_VERIFY |
| **KAIRON Sentinel Shield** (Governance) | 05_SENTINEL + 05_COMPASS + 05_BEACON + 14_SENTINEL |
| **KAIRON Compliance Engine** (RegTech) | Full pipeline + 12_PILOT_KIT + 15_COMPLIANCE |
| **KAIRON Sovereign Edition** (Defense) | Full pipeline + 16_SOVEREIGN + 03_AI_QBFT |

---

## Quick Start

```bash
# Build all Rust services
cd 05_SERVICES && cargo build --release

# Run the Gateway (orchestrates everything)
cd 05_SERVICES/gateway && cargo run

# Verify an artifact offline
python 09_TOOLS/verify_offline.py <artifact.json>
```

---

© 2026 VANIAN TECHNOLOGIES PRIVATE LIMITED / SYNTRIASS LABS
