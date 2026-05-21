# Inclusion Proof Verifier CLI — Usage Guide

`verify_receipt.py` is a standalone tool for verifying that a receipt was included in a published Merkle batch and optionally in a transparency log.

## Prerequisites

Python 3.10+ with two packages: `cryptography` and `cbor2`.

```
pip install cryptography cbor2
```

No access to the original node, developer, or network is required.

## Basic usage

```
python3 verify_receipt.py \
    --receipt  receipt.cbor      \
    --batch    batch.cbor        \
    --proof    proof.json
```

Exits **0** and prints `"verified": true` if all checks pass.  
Exits **1** with a structured JSON reason on any failure.

## Full usage (with transparency log)

```
python3 verify_receipt.py \
    --receipt    receipt.cbor      \
    --batch      batch.cbor        \
    --proof      proof.json        \
    --sth        sth.cbor          \
    --sth-proof  sth_proof.json
```

## What the tool verifies

| Step | What is checked |
|---|---|
| `verify_receipt_signature` | Ed25519 signature on receipt body using `signer_id` embedded in the receipt. |
| `compute_receipt_hash` | SHA3-256 of the canonical receipt body (used as Merkle leaf). |
| `verify_batch_signature` | Ed25519 signature on the batch commitment using the node's key. |
| `verify_inclusion_proof` | RFC 6962-style Merkle proof that the receipt hash is in the batch root. |
| `verify_sth_signature` | (optional) STH is signed by the transparency log service key. |
| `verify_batch_in_sth` | (optional) Batch commitment ID is in the log-of-logs Merkle tree. |

## File formats

- **receipt.cbor**: deterministic CBOR map (schema v1, as per `docs/receipt_schema_v1.md`).
- **batch.cbor**: deterministic CBOR batch commitment (fields: `batch_id`, `root_hash`, `signature`, …).
- **proof.json**: JSON `{"leaf_index": N, "leaf_count": N, "root": "<hex>", "path": [{"hash": "<hex>", "side": "left"|"right"}, …]}`.
- **sth.cbor**: deterministic CBOR signed tree head from the transparency log service.
- **sth_proof.json**: same structure as `proof.json`, for the batch's position in the log-of-logs.

## Example output (success)

```json
{
  "verified": true,
  "steps": [
    {"step": "verify_receipt_signature", "ok": true, "detail": "ok"},
    {"step": "compute_receipt_hash",     "ok": true, "detail": "a3f1..."},
    {"step": "verify_batch_signature",   "ok": true, "detail": "ok"},
    {"step": "verify_inclusion_proof",   "ok": true, "detail": "ok"}
  ],
  "reason": "all checks passed"
}
```

## Example output (failure)

```json
{
  "verified": false,
  "reason": "failed: verify_inclusion_proof: computed root abc1… ≠ def2…"
}
```
