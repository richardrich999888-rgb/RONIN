# tasks/phase_2_identity_and_log.md
## Phase 2 — Node Identity & Append-Only Log

**Precondition:** Phase 1 approved by human.
**Mode:** Code changes permitted within Phase 1 invariants. Receipt schema v1 is frozen.

---

### Task 2.1 — Node Identity (Software Mode + Hardware-Backed Mode)

```
Acceptance: acceptance/phase_2_task_1.md
```

Receipts must be signed by a node-bound key, not an arbitrary process key.

Two modes:

**Software mode (development, CI, demos without hardware):**
- Ed25519 key generated on first run.
- Stored at a configured path with mode `0600`.
- Loaded only by the dedicated signing process.
- Public key written to `evidence/NODE_IDENTITY_<host>.pub`.

**Hardware-backed mode (target deployment):**
- Key resident in a TPM 2.0 (Jetson Orin has TPM availability via expansion or onboard depending on carrier board) or external HSM (YubiHSM, etc.).
- Signing happens via the hardware interface; private key bytes never leave the device.
- Configuration: `runtime/node_identity.toml` with mode selection.

Both modes implement the same `Signer` trait/interface in `core/identity/`. The orchestration layer never sees raw key bytes.

**Honesty requirement:** every receipt records which mode signed it. Software-mode signatures are clearly distinguishable from hardware-backed signatures via a `signer_capability` field in a sidecar metadata block (not in the receipt body, which is frozen). The sidecar is a separate signed structure committing to the receipt hash + capability claim.

Tests:
- Software-mode round trip.
- Hardware-mode round trip if hardware available; else explicit skip with documented reason.
- Refusal to start if configured for hardware mode but no hardware present.

---

### Task 2.2 — Local Append-Only Log

```
Acceptance: acceptance/phase_2_task_2.md
```

Receipts persist to a local append-only log. Required properties:

- Append is atomic. Partial writes on crash leave the log in a recoverable state. Recovery procedure is documented and tested via crash injection.
- The log file is read-only after each append (subsequent appends use a sequence of files or an `O_APPEND`-only handle; the latter is preferred on POSIX).
- A separate, sealed-once-per-day **head pointer** records the latest receipt hash and the count of receipts. The head pointer is signed by the node identity.
- Log files are stored under `var/log/receipts/YYYY/MM/DD/` with deterministic file names.
- Reading the log produces the receipts in append order.

No database. The log is plain files plus a head pointer. Simpler is auditable.

Tests:
- 10,000 append round trip.
- Crash injection mid-append (use a wrapper that aborts after partial write); recovery yields a valid prefix.
- Tamper detection: flipping a byte in any log file invalidates the chain.

---

### Task 2.3 — Merkle Root Export

```
Acceptance: acceptance/phase_2_task_3.md
```

On a configured cadence (default: every N receipts or every T seconds, whichever first), the node:

1. Computes a Merkle tree over all receipt hashes in the log since the last export.
2. Produces a **Merkle batch commitment**: `(batch_id, start_seq, end_seq, root_hash, prev_batch_root, signed_at, signature)`.
3. Writes the batch commitment locally and queues it for sync.

Merkle tree implementation:
- Pure function. Deterministic. Standard binary Merkle tree (RFC 6962-style domain separation: `0x00` prefix for leaves, `0x01` prefix for internal nodes).
- Hash function: SHA3-256 (FIPS 202).
- Tests against known vectors. Tests for inclusion proof generation and verification round-trip.

Inclusion proof: given a receipt hash and a batch root, produce a proof that the receipt was included. Verifier checks the proof against the root.

Tests:
- Inclusion proof for every receipt in a batch verifies.
- Inclusion proof for a non-included hash fails.
- Tampering with a leaf invalidates all proofs in the batch.

---

### Task 2.4 — Transparency Log Service (Single-Tenant Prototype)

```
Acceptance: acceptance/phase_2_task_4.md
```

A small server-side component that accepts batch commitments from nodes and stores them append-only.

Constraints:
- Stateless service logic; storage is append-only files plus a server-side Merkle tree of batch roots ("log of logs").
- HTTP API with three endpoints:
  - `POST /v1/batches` — submit a batch commitment. Returns server-side inclusion proof in the log-of-logs.
  - `GET /v1/batches/{batch_id}` — retrieve a batch commitment.
  - `GET /v1/log/sth` — signed tree head of the log-of-logs.
- Requests authenticated by node identity signature.
- Server signs its responses with a service identity key.

Tests:
- Submit + retrieve round trip.
- Reject batches signed by unknown node.
- Reject batches with broken signatures.
- Signed tree head verifies independently.

This is a prototype, not a production service. Single instance. No replication. No HA. The point is to demonstrate the protocol shape, not to operate it.

---

### Task 2.5 — Inclusion Proof Verifier CLI

```
Acceptance: acceptance/phase_2_task_5.md
```

A standalone CLI binary that takes:
- A receipt file.
- A batch commitment.
- A node-side inclusion proof.
- (Optionally) a transparency log signed tree head and a server-side inclusion proof for the batch.

And outputs `verified` or `failed` with a structured reason.

This is the tool an external evaluator runs to confirm a single receipt's inclusion. It must be usable without access to the node, without access to the original developer, and with a documented one-page usage guide in `docs/verifier_cli.md`.

Cross-platform binary preferred (Go or Rust suggested; if the rest of the stack is Python, a Python CLI is acceptable provided it has no dependencies outside the standard library plus `cryptography` and `cbor2`, both pinned).

---

### Task 2.6 — Operator Binding (Deferred from Phase 3 if Pressure Demands)

If schedule permits, implement here. If not, this task moves to Phase 3.

```
Acceptance: acceptance/phase_2_task_6.md (or phase_3_task_X.md if deferred)
```

Each AI-assisted decision exposed to a human-on-the-loop operator produces an additional **operator receipt** that:

- References the AI inference receipt by its hash.
- Records the operator's action: `accept | override | reject` and a structured rationale field.
- Is signed by an operator identity (separate Ed25519 key bound to the operator's credential — in prototype, a soft key on a smart card or a YubiKey).
- Is appended to the log immediately after the AI receipt it references.

Operator receipts are part of the chain. The chain validator is updated to understand them. They share the receipt schema; only the `payload_kind` (sidecar field, since schema is frozen — alternative: dedicated operator-receipt schema v1) distinguishes them.

If schema rigidity forces a separate operator-receipt schema, define it here as a v1 schema in its own right with the same canonicalisation discipline as the inference receipt.

---

### Phase 2 Stop Point

```
Deliverable: evidence/PHASE_2_COMPLETE.md
```

Required content:
- Task summary.
- Demonstration: a node generates 100 receipts, batches them, submits to the transparency log, an external CLI verifies one of them end-to-end. Show the command sequence and outputs.
- Threat model updated to reflect identity binding and transparency log trust assumptions.
- Recommendation: proceed to Phase 3 / hold / abort.
- Closing line:

  > "Phase 2 complete. Awaiting human approval to proceed to Phase 3."

**Stop.**
