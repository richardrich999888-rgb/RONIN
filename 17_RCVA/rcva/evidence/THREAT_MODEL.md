# THREAT_MODEL.md
## Phase 2 Update — Node Identity & Transparency Log

**Status:** UPDATED — Phase 2  
**Date:** 2026-05-02  
**Previous:** Phase 1 draft (2026-05-01)  
**Next review:** Phase 3 (finalise before TRL 6 sign-off)

---

## 0. Phase 1 Trust Limitations — Mandatory Disclosures

These three statements are true of this build and must be understood by any relying
party before treating receipts as evidence of accountability. They are stated here
explicitly so they cannot be inferred away by omission.

> **Disclosure 1 — Key extractability:**
> Software-mode signing keys are extractable by anyone with host process access.
> The Ed25519 private key is held in process memory and stored on disk at mode 0600.
> Any process running as the same user, any debugger, any memory dump, or any
> backup of the key file defeats the signing guarantee entirely.

> **Disclosure 2 — Replay determinism scope:**
> The replay determinism guarantee holds only on the reference runtime.
> Outside the pinned environment (`cbor2==6.0.1`, `cryptography==47.0.0`,
> CPython 3.13.x, linux/amd64 or linux/arm64), bitwise-identical replay is not
> guaranteed. The replay CLI refuses to execute on a non-matching runtime
> (runtime_hash check), but it cannot detect patched CPython or OS-level
> library substitutions within the same requirements.txt fingerprint.

> **Disclosure 3 — Hardware attestation:**
> Hardware attestation is not implemented in this build.
> There is no TPM binding, no HSM integration, no TEE, and no hardware-backed
> key storage. The system operates entirely in software mode. A Phase 1 receipt
> chain does not prove the signing key was protected by hardware; it only proves
> a specific key signed the receipts.

---

## 1. System Overview

The Receipt Chain Verification Architecture (RCVA) produces signed, chained receipts
for every AI inference operation. The receipt chain enables any third party to:

1. Verify that a specific input was processed by a specific model version.
2. Verify that the output was not altered after production.
3. Detect any gap, reorder, or substitution in the receipt chain.
4. Replay the inference on the reference runtime and confirm the output hash.

**Trust boundary:** The signer holds an Ed25519 private key. Every receipt is signed
with that key and chained to its predecessor via SHA3-256. An attacker who cannot
forge Ed25519 signatures and cannot break SHA3-256 cannot produce an undetected
forged receipt.

---

## 2. Assets

| Asset | Sensitivity | Notes |
|---|---|---|
| Ed25519 private key | Critical | Loss = ability to forge receipts for that signer |
| Receipt chain file | High | Deletion / truncation = loss of audit trail |
| Input bundles | Medium | PII may be present; tampering is detectable |
| Model artefact (`prism_heuristic.py`) | Medium | Substitution detectable via model_hash |
| Reference runtime (`requirements.txt`) | Low | Pinned; deviation causes replay refusal |
| Signer public key (`signer_id`) | Public | Integrity of distribution channel matters |

---

## 3. Threat Actors

| Actor | Capability | Motivation |
|---|---|---|
| External attacker | Network access, limited local access | Forge outputs; deny accountability |
| Insider with read access | Can read key material if improperly stored | Plant false receipts |
| Insider with write access | Can modify files, replace model | Silent output manipulation |
| Infrastructure operator | Can reset keys, modify runtime | Cover-up of deliberate inference manipulation |

---

## 4. Threat Scenarios

### T-01: Private Key Compromise
**Description:** Attacker obtains the Ed25519 private key and generates forged receipts.  
**Impact:** Forged receipts are indistinguishable from authentic ones to the chain
validator (signature check passes). All downstream relying parties are deceived.  
**Mitigations (Phase 1):**
- Key stored at mode 0600 with owner-only access (`core/receipt/signer.py:load_or_create_key`).
- Software key only; hardware attestation deferred to Phase 3.  
**Residual risk:** Software key is vulnerable to process memory extraction and backup theft.  
**Phase 3 treatment:** Hardware security module (HSM) or TPM binding; key attestation certificate.

### T-02: Receipt Deletion / Chain Truncation
**Description:** Attacker deletes the last N receipts from the chain to hide activity.  
**Impact:** Activity is unaccounted for; chain terminates at a prior receipt.  
**Mitigations (Phase 1):**
- Any gap is detected by the chain validator (`BROKEN_CHAIN_LINK`).
- Genesis receipt has known fixed `prev_hash = 0x00…00`; non-genesis with zero prev_hash
  is rejected (`GENESIS_NONZERO_PREV`).  
**Residual risk:** If attacker controls the chain file and knows the last legitimate
receipt hash, they cannot insert forged continuations without the private key, but
they can destroy the tail silently unless an external anchor exists.  
**Phase 2 treatment:** Periodic Merkle root commitments to external transparency log.

### T-03: Receipt Reorder / Replay
**Description:** Attacker reorders receipts or replays an old receipt in place of a new one.  
**Impact:** Audit trail appears to show different activity ordering.  
**Mitigations (Phase 1):**
- `prev_hash` chain link: each receipt commits to its predecessor's canonical body.
  Reorder breaks the link → `BROKEN_CHAIN_LINK`.
- `monotonic_ns` non-decreasing check: backward monotonic time → `MONOTONIC_NS_REGRESSION`.

### T-04: Model Substitution
**Description:** Attacker replaces `prism_heuristic.py` with a modified version that
produces different outputs while leaving receipts intact.  
**Impact:** Historical receipts still verify, but future receipts are produced by
a different model than claimed.  
**Mitigations (Phase 1):**
- `model_hash = SHA3-256(model_artefact_bytes)` committed in every receipt.
- Replay recomputes model_hash and refuses if it does not match (`model_hash_mismatch`).  
**Residual risk:** An attacker who also controls the stored receipt can update `model_hash`
in the receipt — defeated only by the signature check. With the private key, this is defeated.
Without the key, the signature check catches it.

### T-05: Input Tampering
**Description:** Attacker modifies the input bundle after the receipt was issued.  
**Impact:** Receipt appears to cover different input than was actually processed.  
**Mitigations (Phase 1):**
- `input_hash = SHA3-256(input_bytes)` committed in receipt.
- Replay recomputes input_hash and reports `mismatch` with `reason: input_hash`.

### T-06: Output Tampering
**Description:** Attacker modifies the inference output JSON after receipt issuance.  
**Impact:** Different scores than were computed are presented.  
**Mitigations (Phase 1):**
- `output_hash = SHA3-256(canonical_output_JSON)` committed in receipt.
- Replay recomputes and reports `mismatch` with `reason: output_hash`.

### T-07: Runtime Substitution
**Description:** Attacker replaces the runtime (different library versions, patched Python).  
**Impact:** Replay on the attacker-supplied runtime may produce different output and
still show `{"result": "ok"}` if the replay CLI is also replaced.  
**Mitigations (Phase 1):**
- `runtime_hash = SHA3-256(requirements.txt)` committed in receipt.
- Replay checks runtime_hash before executing; refuses if mismatch.
- Dockerfile pins base image by digest.  
**Residual risk:** runtime_hash covers only `requirements.txt`. A patched CPython or
OS library is not detected at this level.  
**Phase 3 treatment:** Container image digest check in the demonstration runbook.

### T-08: Forged Schema Version
**Description:** Attacker embeds `schema_version != 1` to confuse the validator.  
**Impact:** Receipt may be accepted or rejected unpredictably by different verifiers.  
**Mitigations (Phase 1):**
- Chain validator enforces `schema_version == 1` (`WRONG_SCHEMA_VERSION`).

### T-09: Side-Channel Timing Analysis
**Description:** Attacker uses `timestamp_ns` / `monotonic_ns` deltas to infer
which inputs caused slow inference (e.g., borderline classification cases).  
**Impact:** Input sensitivity inference; possible to identify edge cases.  
**Mitigations (Phase 1):** None — timing is intentionally recorded for auditability.  
**Residual risk:** Acknowledged. Not a forgery risk; a privacy risk. Out of scope for Phase 1.

### T-10: Clock Manipulation (timestamp_ns)
**Description:** Attacker manipulates wall-clock `timestamp_ns` to make receipts appear
issued at a different time.  
**Impact:** Chain still validates (timestamps are informational, not part of prev_hash);
but audit log shows wrong times.  
**Mitigations (Phase 1):**
- `monotonic_ns` is non-decreasing (enforced by chain validator); monotonic clock is
  harder to manipulate than wall clock.  
**Residual risk:** An attacker with OS access can manipulate both clocks.  
**Phase 3 treatment:** External time-stamping authority (RFC 3161) binding.

---

## 5. Attack Surface Summary

| Surface | Exposed In | Controls In Place |
|---|---|---|
| Private key storage | `~/.rcva_signer.key` (default) | 0600 permissions |
| Chain file storage | Operator-defined path | File system ACLs (operator responsibility) |
| Replay CLI stdin/file args | `replay` executable | Input validated before hash computation |
| CBOR decode path | `schema.py:decode_receipt` | Strict decode; rejects non-map, extra fields |
| Runtime environment | Docker container | Pinned base image digest |

---

## 6. Out-of-Scope (Phase 1)

- Hardware attestation (TPM, HSM) — Phase 3.
- Transparency log external anchoring — Phase 2.
- Network-level attacks (MitM on log export) — Phase 2.
- Cross-architecture replay determinism — acknowledged limitation (REFERENCE_RUNTIME.md).
- Supply-chain attack on Python packages — mitigated by `--no-deps` install and pinned versions; full SBOM out of scope for Phase 1.

---

## 7. Phase 2 Trust Additions

Phase 2 closes two Phase 1 residual risks and introduces new trust assumptions.

### Phase 2 Closures

**T-02 closure — External Merkle root anchoring (TM-05 CLOSED):**  
Batch commitments are submitted to the single-tenant Transparency Log service.
The service issues a Signed Tree Head (STH) over a log-of-logs Merkle tree.
An external evaluator can verify any receipt's inclusion using only
`verify_receipt.py`, the receipt, the batch commitment, and the STH.
Chain truncation now requires compromising both the local log *and* the
transparency log STH — a materially harder attack.

**T-01 partial mitigation — Signer capability sidecar:**  
Every receipt is accompanied by a signed sidecar recording whether the
signing key is software-mode or hardware-backed. An external verifier
cannot be deceived into thinking a software key is hardware-backed.

### New Phase 2 Trust Assumptions

| Assumption | Description |
|---|---|
| TA-P2-1 | The Transparency Log service is operated by a different administrative domain from the node. If the same entity controls both, the two-domain tamper-evidence property does not hold. |
| TA-P2-2 | The service identity key (`svc_signer`) is protected at least as well as the node key. A compromised service key allows forging STHs. |
| TA-P2-3 | The batch submission channel (HTTP + `X-Node-Signature`) is not authenticated for transport integrity (no TLS in prototype). A network attacker can replay or drop batch submissions. TLS is required before production deployment. |
| TA-P2-4 | The node registration check in the prototype is honour-system: the service accepts any node that presents a valid self-signed commitment. A production service must maintain an explicit allowlist of registered node public keys. |

### New Threat Scenarios

**T-11: Transparency Log STH Forgery**  
*Description:* Attacker with the service private key signs a false STH omitting
certain batches.  
*Impact:* External verifiers are deceived into thinking a batch was never submitted.  
*Mitigations:* STH is signed by service identity key; forgery requires key compromise.
Service key is a separate Ed25519 key (not the node key).  
*Residual risk:* Phase 2 service has no HA, no replication, and no external audit log.
Single-instance failure = loss of STH.  
*Phase 3 treatment:* Evaluate witness co-signing of STH.

**T-12: Batch Submission Replay/Drop (No Transport Auth)**  
*Description:* A network attacker between node and service drops batch submissions,
causing the transparency log to have gaps.  
*Impact:* Receipt chain exists locally; external log has gaps; gap is detectable
but not preventable without transport security.  
*Mitigations:* Batch sequence numbers and `prev_batch_root` allow gap detection.  
*Phase 3 treatment:* Add TLS to the transparency log service endpoint.

---

## 8. Open Items

| ID | Description | Target |
|---|---|---|
| TM-01 | Hardware key storage recommendation (HSM/TPM evaluation) | Phase 3 |
| TM-02 | External time-stamp authority binding | Phase 3 |
| TM-03 | SBOM generation and supply-chain attestation | Phase 3 |
| TM-04 | Container image digest verification in runbook | Phase 3 |
| TM-05 | Merkle root external anchoring (transparency log) | **CLOSED Phase 2** |
| TM-06 | TLS on transparency log service | Phase 3 |
| TM-07 | Transparency log service STH witness co-signing | Phase 3 |
| TM-08 | Node registration explicit allowlist (not honour-system) | Phase 3 |
