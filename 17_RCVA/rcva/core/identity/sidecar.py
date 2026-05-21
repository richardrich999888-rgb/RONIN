"""
core/identity/sidecar.py — Signer capability sidecar (Phase 2, Task 2.1).

Every receipt is accompanied by a *capability sidecar*: a small signed
structure that:
  - Commits to the receipt body hash (receipt_hash).
  - Records which signing mode produced the receipt (signer_capability).
  - Is itself signed by the node identity key.

The sidecar is NOT part of the frozen receipt schema v1.  It lives
alongside the receipt in the log and in batch commitments.  Verifiers use
it to distinguish software-mode from hardware-backed signatures without
touching the frozen receipt body.

Sidecar wire format (deterministic CBOR, canonical=True):
  {
    "sidecar_version":   1           (uint)
    "receipt_hash":      bytes(32)   SHA3-256 of canonical receipt body
    "signer_id":         bytes(32)   Ed25519 public key (same as receipt)
    "signer_capability": str         "software" | "hardware"
    "timestamp_ns":      uint        wall-clock ns at sidecar creation
    "signature":         bytes(64)   Ed25519 sig over canonical sidecar body
  }

canonical sidecar body = all fields except "signature", encoded as
  deterministic CBOR (canonical=True).
"""

from __future__ import annotations

import hashlib
import time
from typing import Optional

import cbor2

from .signer import Signer

SIDECAR_VERSION = 1


def _sha3_256(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _canonical_body(sidecar: dict) -> bytes:
    body = {k: v for k, v in sidecar.items() if k != "signature"}
    return cbor2.dumps(body, canonical=True)


def build_sidecar(
    receipt_hash_bytes: bytes,
    signer: Signer,
    *,
    timestamp_ns: Optional[int] = None,
) -> dict:
    """
    Build and sign a capability sidecar for a receipt.

    receipt_hash_bytes: SHA3-256 of the canonical receipt body (from
        core.receipt.schema.receipt_hash()).
    signer: the node Signer; provides signer_id, mode, and sign().
    """
    if len(receipt_hash_bytes) != 32:
        raise ValueError("receipt_hash_bytes must be 32 bytes")
    if timestamp_ns is None:
        timestamp_ns = time.time_ns()

    sidecar: dict = {
        "sidecar_version":   SIDECAR_VERSION,
        "receipt_hash":      receipt_hash_bytes,
        "signer_id":         signer.signer_id,
        "signer_capability": signer.mode,
        "timestamp_ns":      timestamp_ns,
        "signature":         bytes(64),  # placeholder
    }
    body = _canonical_body(sidecar)
    sidecar["signature"] = signer.sign(body)
    return sidecar


def encode_sidecar(sidecar: dict) -> bytes:
    """Encode a sidecar dict as deterministic CBOR."""
    return cbor2.dumps(sidecar, canonical=True)


def decode_sidecar(data: bytes) -> dict:
    """Decode a CBOR-encoded sidecar and do basic structural validation."""
    try:
        s = cbor2.loads(data)
    except Exception as exc:
        raise ValueError(f"CBOR decode failed: {exc}") from exc
    if not isinstance(s, dict):
        raise ValueError("Sidecar must decode to a CBOR map")
    required = {
        "sidecar_version", "receipt_hash", "signer_id",
        "signer_capability", "timestamp_ns", "signature",
    }
    missing = required - s.keys()
    if missing:
        raise ValueError(f"Missing sidecar fields: {missing}")
    if s["sidecar_version"] != SIDECAR_VERSION:
        raise ValueError(f"sidecar_version must be {SIDECAR_VERSION}")
    if not isinstance(s["receipt_hash"], (bytes, bytearray)) or len(s["receipt_hash"]) != 32:
        raise ValueError("receipt_hash must be bytes(32)")
    if not isinstance(s["signer_id"], (bytes, bytearray)) or len(s["signer_id"]) != 32:
        raise ValueError("signer_id must be bytes(32)")
    if s["signer_capability"] not in ("software", "hardware"):
        raise ValueError(f"signer_capability must be 'software' or 'hardware', got {s['signer_capability']!r}")
    if not isinstance(s["signature"], (bytes, bytearray)) or len(s["signature"]) != 64:
        raise ValueError("signature must be bytes(64)")
    return s


def verify_sidecar(sidecar: dict) -> bool:
    """
    Verify a sidecar's Ed25519 signature using the embedded signer_id.
    Returns True if valid, False otherwise.
    """
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        pub = Ed25519PublicKey.from_public_bytes(bytes(sidecar["signer_id"]))
        body = _canonical_body(sidecar)
        pub.verify(bytes(sidecar["signature"]), body)
        return True
    except Exception:
        return False


def export_public_key(signer: Signer, evidence_dir: str) -> str:
    """
    Write the node's raw Ed25519 public key (hex) to
    evidence/NODE_IDENTITY_<host>.pub and return the file path.
    """
    import socket
    from pathlib import Path

    host = socket.gethostname()
    path = Path(evidence_dir) / f"NODE_IDENTITY_{host}.pub"
    path.write_text(signer.signer_id.hex() + "\n", encoding="utf-8")
    return str(path)
