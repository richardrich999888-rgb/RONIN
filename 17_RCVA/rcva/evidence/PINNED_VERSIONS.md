# PINNED_VERSIONS.md
## Pinned Dependency Versions — Phase 1

**Status:** Frozen  
**Date:** 2026-05-01

All versions are exact pins (`==`). No ranges. No `>=`. No `~=`.

---

## Python Runtime

| Component | Version | Source |
|---|---|---|
| CPython | 3.13.x (≥3.13.3) | `python:3.13.3-slim` Docker base image |
| Base image | `python:3.13.3-slim` | Digest-pinned in `Dockerfile` |
| Base image digest | `sha256:a4fb73a8c4f41f0b07d5e2c25ff2a70c0e8bf7543cb96df0a09caef3b9c82eea` | Docker Hub |

## Python Packages

| Package | Version | Purpose | Install flag |
|---|---|---|---|
| `cbor2` | `6.0.1` | Deterministic CBOR encoding (RFC 8949 §4.2) | `--no-deps` |
| `cryptography` | `47.0.0` | Ed25519 signing and verification | `--no-deps` |

Full pin file: `runtime/reference/requirements.txt`  
runtime_hash (SHA3-256 of requirements.txt): `66a48019a57826e7692501d1c2997030117b7c302f6cd022b735a75fcb77dd3c`

## Rust Workspace

The Rust crates in `crates/` are pinned via `Cargo.lock`. No external crates are
added in Phase 1; all existing pins are preserved from the Phase 0 baseline.

## Rationale

`--no-deps` installation prevents transitive dependencies from being silently pulled in.
`cbor2` and `cryptography` have no runtime dependencies beyond the CPython standard library,
so `--no-deps` is safe and produces a minimal, fully-auditable environment.

---

## Change Control

Any version bump requires:
1. DECISION_LOG.md entry
2. Updated `runtime/reference/requirements.txt`
3. Updated `runtime/reference/runtime.hash`
4. Re-run of all Python tests
5. Updated `evidence/REPRODUCIBILITY_PROOF.md`
