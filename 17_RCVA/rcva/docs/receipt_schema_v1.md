# Receipt Schema v1
## FROZEN — Phase 1

Any change to this schema requires an explicit human approval and a DECISION-N
entry in `evidence/DECISION_LOG.md`. The schema version field must be bumped
and a migration plan provided.

---

## Fields

| Field | Type | Length | Description |
|---|---|---|---|
| `schema_version` | uint | — | Always `1` |
| `receipt_id` | bytes | 16 | Ephemeral random identifier; not security-critical |
| `prev_hash` | bytes | 32 | SHA3-256 of preceding canonical body; `0x00…00` for genesis |
| `input_hash` | bytes | 32 | SHA3-256 of canonical input bundle (UTF-8 text bytes) |
| `model_hash` | bytes | 32 | SHA3-256 of model artefact bytes (`workload/prism_heuristic.py`) |
| `runtime_hash` | bytes | 32 | SHA3-256 of `runtime/reference/requirements.txt` |
| `output_hash` | bytes | 32 | SHA3-256 of canonical output JSON (see below) |
| `timestamp_ns` | uint | — | Wall-clock nanoseconds since Unix epoch |
| `monotonic_ns` | uint | — | Monotonic clock nanoseconds (non-decreasing) |
| `signer_id` | bytes | 32 | Ed25519 public key (raw 32 bytes) |
| `signature` | bytes | 64 | Ed25519 signature over canonical body (excludes this field) |

**Floats are forbidden in the receipt body.** All numeric values are non-negative integers
or hashes-of-floats stored as bytes.

---

## Encoding

Deterministic CBOR per RFC 8949 §4.2, using `cbor2.dumps(receipt, canonical=True)`.

- Map keys sorted by encoded byte length, then lexicographically.
- All integers minimally encoded.
- Byte strings with correct major type (2).
- No floating-point values in the body.

---

## Canonical Body

The **canonical body** is the CBOR encoding of all fields **except** `signature`.
It is the input to both the signature and the chain hash:

```
canonical_body   = CBOR({all fields except signature})
prev_hash_N+1    = SHA3-256(canonical_body_N)
signature        = Ed25519_sign(signer_private_key, canonical_body)
```

---

## Output Canonicalisation (PRISM heuristic workload)

The `output_hash` field is computed from the deterministic subset of inference output.
`processing_ms` is excluded (time-dependent, non-deterministic across runs).

```python
import json, hashlib

output_canonical = json.dumps(
    {
        "cape_score":     result.cape_score,
        "eacd_score":     result.eacd_score,
        "ensemble_score": result.ensemble_score,
        "mpcv_score":     result.mpcv_score,
    },
    sort_keys=True,
    separators=(",", ":"),
).encode("utf-8")

output_hash = hashlib.sha3_256(output_canonical).digest()
```

---

## Implementation

- `core/receipt/schema.py` — encoding, decoding, hashing
- `core/receipt/signer.py` — Ed25519 key management and signing
- `core/receipt/chain.py` — chain validator
- `core/receipt/issue.py` — receipt issuance (inference + receipt construction)
- `tests/schema/test_canonical_encoding.py` — 20 tests, all PASS
