# acceptance/phase_2.md
## Phase 2 Acceptance Criteria — Machine-Checkable

---

### Task 2.1 — Node Identity

PASS if:
- Software-mode key generation produces a key file at the configured path with mode `0600`.
- Public key is exported to `evidence/NODE_IDENTITY_<host>.pub`.
- Receipts signed in software mode verify against that public key.
- The `Signer` interface has at least two implementations: software, hardware-stub. Hardware-stub returns clear error if real hardware is absent and the config requested it.
- Sidecar `signer_capability` block is signed and references the receipt hash.

FAIL if:
- Raw key bytes appear in any module outside `core/identity/`.
- A receipt does not have a corresponding capability sidecar.
- Software-mode and hardware-mode signatures are indistinguishable from the verifier's perspective.

---

### Task 2.2 — Local Append-Only Log

PASS if:
- 10,000-receipt round trip test passes.
- Crash injection test (process killed mid-append) leaves a recoverable log; recovery yields a valid prefix; the chain validator confirms the prefix.
- Tampering with any byte of any log file is detected by chain validation.
- Log files are in `var/log/receipts/YYYY/MM/DD/` with deterministic names.
- The signed daily head pointer exists and is verifiable.

FAIL if:
- Crash leaves an unrecoverable log.
- A database (SQLite, etc.) is used for the primary log store.

---

### Task 2.3 — Merkle Root Export

PASS if:
- Merkle tree implementation passes RFC 6962-style known-vector tests.
- Inclusion proof generation + verification round trip passes for every receipt in a 1,000-receipt batch.
- Inclusion proof for a non-included hash fails verification.
- Modified leaf invalidates all proofs in the batch.

FAIL if:
- Hash domain separation (leaf vs internal) is missing.
- Proofs do not verify deterministically.

---

### Task 2.4 — Transparency Log Service

PASS if:
- Submit + retrieve round trip works against the prototype service.
- Service rejects batches signed by unregistered nodes.
- Service rejects malformed signatures.
- Signed tree head verifies independently using only the service's published service-identity public key.

FAIL if:
- Service accepts unsigned batches.
- Signed tree head signature does not verify.

---

### Task 2.5 — Inclusion Proof Verifier CLI

PASS if:
- CLI binary verifies a valid receipt + batch + inclusion proof, exits 0.
- CLI rejects a tampered proof, exits non-zero with a structured reason.
- `docs/verifier_cli.md` is one page or less and gives a complete usage example.
- CLI runs on a machine that has never had the development environment installed (verified by independent walkthrough in Phase 3).

FAIL if:
- CLI requires the developer's environment to run.
- CLI silently accepts a tampered proof.

---

### Task 2.6 — Operator Binding (if executed in Phase 2)

PASS if:
- Each AI receipt that exposes a decision to an operator has a corresponding operator receipt referencing it by hash.
- Operator receipts carry a separate signature from a separate operator-bound key.
- Chain validator understands operator receipts and validates them in sequence with AI receipts.

FAIL if:
- Operator receipt signing key is the same key as the node identity key.
- Operator receipts are not part of the validated chain.

---

### Phase 2 Overall PASS Gate

All Task 2.1–2.5 PASS (2.6 if executed here).
End-to-end demo: 100 receipts → batch → submit → external CLI verifies one receipt's inclusion. Recorded in `evidence/PHASE_2_COMPLETE.md`.
