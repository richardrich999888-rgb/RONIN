"""
Receipt schema v1 — canonical CBOR encoding and SHA3-256 hashing.

Schema (all fields required):
  schema_version : uint         always 1
  receipt_id     : bytes(16)    ephemeral random identifier
  prev_hash      : bytes(32)    SHA3-256 of preceding canonical body; zeros for genesis
  input_hash     : bytes(32)    SHA3-256 of canonical input bundle
  model_hash     : bytes(32)    SHA3-256 of model artefact bytes
  runtime_hash   : bytes(32)    SHA3-256 of runtime descriptor bytes
  output_hash    : bytes(32)    SHA3-256 of canonical output bundle
  timestamp_ns   : uint         wall-clock nanoseconds since epoch
  monotonic_ns   : uint         monotonic clock nanoseconds
  signer_id      : bytes(32)    Ed25519 public key (raw 32 bytes)
  signature      : bytes(64)    Ed25519 sig over canonical body (excludes this field)

Encoding: deterministic CBOR per RFC 8949 §4.2 (cbor2 canonical=True).
  - Map keys sorted by encoded byte length then lexicographically.
  - Integers minimally encoded.
  - Floats forbidden in receipt body; all numeric values are integers or
    hashes-of-floats (bytes).

Frozen at Phase 1. Any change requires a DECISION-N entry in evidence/DECISION_LOG.md.
"""

import hashlib
import os
import time
from typing import Callable, Optional

import cbor2

SCHEMA_VERSION: int = 1
GENESIS_PREV_HASH: bytes = bytes(32)

_REQUIRED_FIELDS = frozenset([
    "schema_version", "receipt_id", "prev_hash", "input_hash",
    "model_hash", "runtime_hash", "output_hash", "timestamp_ns",
    "monotonic_ns", "signer_id", "signature",
])
_BODY_FIELDS = _REQUIRED_FIELDS - {"signature"}

_FIELD_LENGTHS: dict[str, Optional[int]] = {
    "schema_version": None,    # uint
    "receipt_id":     16,
    "prev_hash":      32,
    "input_hash":     32,
    "model_hash":     32,
    "runtime_hash":   32,
    "output_hash":    32,
    "timestamp_ns":   None,    # uint
    "monotonic_ns":   None,    # uint
    "signer_id":      32,
    "signature":      64,
}


def sha3_256(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _validate_fields(receipt: dict) -> None:
    missing = _REQUIRED_FIELDS - receipt.keys()
    if missing:
        raise ValueError(f"Missing receipt fields: {missing}")
    extra = receipt.keys() - _REQUIRED_FIELDS
    if extra:
        raise ValueError(f"Unknown receipt fields (schema is frozen): {extra}")

    if receipt["schema_version"] != SCHEMA_VERSION:
        raise ValueError(f"schema_version must be {SCHEMA_VERSION}")

    for field, expected_len in _FIELD_LENGTHS.items():
        val = receipt[field]
        if expected_len is None:
            if isinstance(val, float):
                raise ValueError(f"Floats forbidden in receipt body ({field})")
            if isinstance(val, bool) or not isinstance(val, int) or val < 0:
                raise ValueError(f"{field} must be a non-negative integer")
        else:
            if not isinstance(val, (bytes, bytearray)) or len(val) != expected_len:
                raise ValueError(f"{field} must be bytes of length {expected_len}")


def canonical_body_bytes(receipt: dict) -> bytes:
    """Encode receipt body (all fields except signature) as deterministic CBOR."""
    _validate_fields(receipt)
    body = {k: bytes(v) if isinstance(v, bytearray) else v
            for k, v in receipt.items() if k != "signature"}
    return cbor2.dumps(body, canonical=True)


def receipt_hash(receipt: dict) -> bytes:
    """SHA3-256 of the canonical receipt body (used as prev_hash of successor)."""
    return sha3_256(canonical_body_bytes(receipt))


def encode_receipt(receipt: dict) -> bytes:
    """Encode the full receipt (including signature) as deterministic CBOR."""
    _validate_fields(receipt)
    full = {k: bytes(v) if isinstance(v, bytearray) else v
            for k, v in receipt.items()}
    return cbor2.dumps(full, canonical=True)


def decode_receipt(data: bytes) -> dict:
    """Decode a CBOR-encoded receipt and validate its structure."""
    try:
        receipt = cbor2.loads(data)
    except Exception as exc:
        raise ValueError(f"CBOR decode failed: {exc}") from exc
    if not isinstance(receipt, dict):
        raise ValueError("Receipt must decode to a CBOR map")
    _validate_fields(receipt)
    return receipt


def build_receipt(
    *,
    prev_hash: bytes,
    input_hash: bytes,
    model_hash: bytes,
    runtime_hash: bytes,
    output_hash: bytes,
    signer_id: bytes,
    sign_fn: Callable[[bytes], bytes],
    receipt_id: Optional[bytes] = None,
    timestamp_ns: Optional[int] = None,
    monotonic_ns: Optional[int] = None,
) -> dict:
    """
    Construct and sign a receipt.

    sign_fn: callable that takes the canonical body bytes and returns a 64-byte
             Ed25519 signature.
    receipt_id, timestamp_ns, monotonic_ns: injectable for deterministic tests;
             randomly/live-generated in production.
    """
    if receipt_id is None:
        receipt_id = os.urandom(16)
    if timestamp_ns is None:
        timestamp_ns = time.time_ns()
    if monotonic_ns is None:
        monotonic_ns = time.monotonic_ns()

    receipt = {
        "schema_version": SCHEMA_VERSION,
        "receipt_id":     receipt_id,
        "prev_hash":      prev_hash,
        "input_hash":     input_hash,
        "model_hash":     model_hash,
        "runtime_hash":   runtime_hash,
        "output_hash":    output_hash,
        "timestamp_ns":   timestamp_ns,
        "monotonic_ns":   monotonic_ns,
        "signer_id":      signer_id,
        "signature":      bytes(64),    # placeholder
    }

    body = canonical_body_bytes(receipt)
    sig = sign_fn(body)
    if not isinstance(sig, (bytes, bytearray)) or len(sig) != 64:
        raise ValueError("sign_fn must return exactly 64 bytes")
    receipt["signature"] = bytes(sig)
    return receipt
