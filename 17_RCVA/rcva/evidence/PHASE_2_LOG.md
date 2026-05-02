# evidence/PHASE_2_LOG.md
## Phase 2 — Node Identity & Append-Only Log — Task Log

**Executor:** Claude Code (AI assistant)  
**Date:** 2026-05-02

---

### Task 2.1 — Node Identity

**Files touched:**
- `core/identity/__init__.py` (new)
- `core/identity/signer.py` (new) — `Signer` ABC, `SoftwareSigner`, `HardwareStubSigner`, `load_signer()`
- `core/identity/sidecar.py` (new) — capability sidecar build/encode/decode/verify, `export_public_key()`
- `runtime/node_identity.toml` (new) — mode/key_path config
- `evidence/NODE_IDENTITY_Richards-MacBook-Air.local.pub` (new) — exported node public key
- `tests/identity/test_node_identity.py` (new) — 24 tests

**Test results:** 24/24 PASS

**Deviations from spec:** None.  
Hardware-mode is stubbed as specified; `load_signer(hardware)` raises `HardwareUnavailable` immediately, so the node refuses to start — which is the required behaviour.

---

### Task 2.2 — Local Append-Only Log

**Files touched:**
- `core/log/__init__.py` (new)
- `core/log/appender.py` (new) — `LogAppender` (O_APPEND, length-prefix framing), `recover_log()`, `read_log()`
- `core/log/head.py` (new) — `build_head_pointer()`, `write_head_pointer()`, `read_head_pointer()`, `verify_head_pointer()`
- `tests/log/test_append_only_log.py` (new) — 17 tests

**Test results:** 17/17 PASS including:
- 10,000-receipt round trip
- Crash injection (partial tail, partial length prefix) → recovery yields valid prefix
- Chain validation of recovered prefix
- Single byte tamper → chain validation fails
- Signed head pointer round trip and tamper detection

**Deviations from spec:** None. Used O_APPEND on POSIX as specified. No database.

---

### Task 2.3 — Merkle Root Export

**Files touched:**
- `core/merkle/__init__.py` (new)
- `core/merkle/tree.py` (new) — `MerkleTree`, `InclusionProof`, `verify_inclusion_proof()`; RFC 6962 domain separation
- `core/merkle/batch.py` (new) — `BatchCommitment`, `build_batch_commitment()`, `encode_batch_commitment()`, `decode_batch_commitment()`, `verify_batch_signature()`
- `tests/merkle/test_merkle.py` (new) — 25 tests

**Test results:** 25/25 PASS including:
- Known-vector tests (leaf, 2-leaf, 3-leaf, 4-leaf, determinism, empty tree)
- Inclusion proof for all 1,000 leaves in a 1,000-leaf batch
- Non-included hash fails verification
- Modified leaf invalidates all proofs (root changes)
- Batch commitment encode/decode/signature round trip

**Deviations from spec:** None. SHA3-256 with `0x00`/`0x01` domain separation prefixes as required.

---

### Task 2.4 — Transparency Log Service

**Files touched:**
- `transparency/__init__.py` (new)
- `transparency/store.py` (new) — `BatchStore`, `verify_sth()`; append-only files + log-of-logs Merkle tree; STH signing
- `transparency/server.py` (new) — `TransparencyApp`; 3 endpoints (POST /v1/batches, GET /v1/batches/{id}, GET /v1/log/sth); `X-Node-Signature` auth; `run_server()` for standalone HTTP
- `tests/transparency/test_transparency_log.py` (new) — 12 tests

**Test results:** 12/12 PASS including:
- Submit + retrieve round trip
- Unregistered node rejected (403)
- Missing/wrong/tampered request signature rejected (401)
- Broken inner commitment signature rejected (400)
- STH verifies with service key only (not node key)
- STH tree_size grows monotonically
- Server-side inclusion proof in log-of-logs verifies

**Deviations from spec:** None. Stateless service logic; storage is append-only files.

---

### Task 2.5 — Inclusion Proof Verifier CLI

**Files touched:**
- `verify_receipt.py` (new) — standalone CLI; deps: `cryptography`, `cbor2` only
- `docs/verifier_cli.md` (new) — one-page usage guide
- `tests/verifier/test_verifier_cli.py` (new) — 9 tests

**Test results:** 9/9 PASS including:
- Valid receipt exits 0
- Tampered receipt exits 1
- Wrong receipt for proof exits 1
- Tampered proof exits 1
- Tampered batch signature exits 1
- Full pipeline with STH + server-side proof verified
- Structured reason on failure
- Doc exists and is ≤80 lines

**Deviations from spec:** None. Self-contained; no developer environment needed.

---

### Threat Model Update

`evidence/THREAT_MODEL.md` updated:
- Status promoted to Phase 2
- Phase 2 trust additions section added (TA-P2-1 through TA-P2-4)
- T-11 and T-12 new threat scenarios added
- TM-05 (Merkle root external anchoring) closed
- TM-06, TM-07, TM-08 added as Phase 3 open items
