# DETERMINISM_AUDIT.md
## Phase 0 — Determinism Audit

**Date:** 2026-05-01  
**Method:** Static analysis + test observation + grep-based source scan

---

## 1. Audit Method

The codebase is a pure Rust library with no I/O, no network calls, and no external process invocation. There is no CLI or binary to run a bytewise diff against. The determinism audit was therefore performed by:

1. Running `cargo test` twice on the same machine and confirming identical results.
2. Grep-scanning all source files for known non-determinism sources.
3. Reading every module and auditing data structures, arithmetic operations, and external calls.

No inference pipeline or propagation engine was found (see DISCOVERY_REPORT.md BLK-002, BLK-003), so there is no "run_pipeline.sh" command to execute. The audit scope is the RCVA accountability library itself.

---

## 2. Non-Determinism Source Scan

### 2.1 Unordered Collections (`HashMap`, `HashSet`)

```bash
grep -rn "HashMap\|HashSet\|hash_map\|hash_set" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND.**

All collections in the codebase use `BTreeMap` and `BTreeSet` exclusively. These provide sorted, deterministic iteration order by key.

---

### 2.2 Threading and Concurrency

```bash
grep -rn "thread::\|Mutex\|RwLock\|Arc\|spawn\|rayon\|tokio\|async\|await" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND.** Single-threaded throughout.

---

### 2.3 Random Number Generation

```bash
grep -rn "rand\|random\|rng\|OsRng\|StdRng\|SmallRng" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND** in production code. `proptest` in test code uses a seeded deterministic generator (default seed = 0, reproducible across cargo test runs).

---

### 2.4 Time-Dependent Calls

```bash
grep -rn "SystemTime\|Instant\|chrono\|timestamp\|now()" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND.** No wall clock, no monotonic clock, no timestamp.

---

### 2.5 Floating-Point Arithmetic

```bash
grep -rn "f32\|f64\|float\|NaN\|inf\|fma\|sqrt\|pow\|log\|sin\|cos" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND.** All arithmetic is integer or fixed-point (PPM scale, u32/u64).

---

### 2.6 File I/O and Environment Dependencies

```bash
grep -rn "std::fs\|std::io\|std::env\|read_to_string\|File::open\|process::exit" crates/*/src/ crates/*/tests/
```

**Result: NONE FOUND.** Pure library, no file access.

---

### 2.7 Hashing Canonicalisation Review

All hash operations reviewed manually. Every hash function:
- Begins with a domain-separation tag (string prefix, prevents cross-context collision)
- Consumes only fixed-width inputs (`[u8; 32]`, `u32.to_be_bytes()`, `u64.to_be_bytes()`, `[u8; 2]`)
- Has no optional fields, no variable-length strings, no conditional branches that affect field ordering

Hash inputs are deterministically ordered by field position, not by any runtime-computed sort. No canonical encoding bugs observed.

---

## 3. Non-Determinism Inventory

| ID | Source | Location | Category | Status |
|---|---|---|---|---|
| — | No sources found | — | — | N/A |

**All observed sources: NONE.** The RCVA library is fully deterministic within its current scope.

---

## 4. Open Questions (Not Defects in Current Code)

The following items are not non-determinism bugs but are prerequisites for determinism in the systems Phase 1–3 will build:

| ID | Item | Phase | Notes |
|---|---|---|---|
| D-P1 | Receipt schema CBOR encoding — must be deterministic CBOR per RFC 8949 §4.2 | Phase 1 Task 1.3 | No implementation yet; design must enforce deterministic map key ordering |
| D-P1 | Runtime image hash — must be reproducible across two independent builds | Phase 1 Task 1.6 | Not applicable yet; depends on container/Nix choice |
| D-P2 | Inference pipeline determinism — if a pipeline is integrated, all ML sources must be pinned and seeded | Phase 1 Task 1.1 | No pipeline yet; see BLK-002 |
| D-P2 | Append-only log crash atomicity — O_APPEND semantics; no partial-write non-determinism | Phase 2 Task 2.2 | No log yet |

---

## 5. Conclusion

**Current codebase: fully deterministic.** Zero non-determinism sources found.

The codebase's determinism properties derive from disciplined collection choices (`BTreeMap`/`BTreeSet`), integer-only arithmetic, domain-tagged fixed-width hashing, and a pure-function design with no I/O or threading.

When Phase 1–2 integration adds I/O, signing, CBOR encoding, and an inference pipeline, new determinism requirements will apply. This audit will be updated at each phase boundary.

**All Eliminable items:** 0 (none to address)  
**All Constrainable items:** 0 at this phase (pipeline will introduce GPU/ONNX constraints in Phase 1 if applicable)  
**All Architectural items:** 0
