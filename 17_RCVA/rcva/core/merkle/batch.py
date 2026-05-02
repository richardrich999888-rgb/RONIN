"""
core/merkle/batch.py — Merkle batch commitment (Phase 2, Task 2.3).

A batch commitment is produced after every N receipts (or T seconds) and
contains:
  - batch_id:        bytes(32)  SHA3-256 of (start_seq ‖ end_seq ‖ root_hash)
  - start_seq:       uint       first receipt sequence number in batch
  - end_seq:         uint       last receipt sequence number in batch (inclusive)
  - root_hash:       bytes(32)  Merkle root over receipt hashes in batch
  - prev_batch_root: bytes(32)  Merkle root of previous batch (zeros for first)
  - signed_at:       uint       wall-clock ns
  - signer_id:       bytes(32)  node Ed25519 public key
  - signature:       bytes(64)  Ed25519 sig over canonical body (excl. signature)

Wire format: deterministic CBOR, canonical=True.
"""

from __future__ import annotations

import hashlib
import time
from dataclasses import dataclass
from typing import Optional

import cbor2

from core.identity.signer import Signer
from core.merkle.tree import MerkleTree

GENESIS_PREV_BATCH_ROOT = bytes(32)


def _sha3(data: bytes) -> bytes:
    return hashlib.sha3_256(data).digest()


def _canonical_body(commitment: dict) -> bytes:
    body = {k: v for k, v in commitment.items() if k != "signature"}
    return cbor2.dumps(body, canonical=True)


@dataclass
class BatchCommitment:
    batch_id: bytes       # 32 bytes
    start_seq: int
    end_seq: int
    root_hash: bytes      # 32 bytes — Merkle root
    prev_batch_root: bytes  # 32 bytes
    signed_at: int
    signer_id: bytes      # 32 bytes
    signature: bytes      # 64 bytes
    tree: MerkleTree      # retained for proof generation (not serialised)

    def to_dict(self) -> dict:
        return {
            "batch_id":        self.batch_id,
            "start_seq":       self.start_seq,
            "end_seq":         self.end_seq,
            "root_hash":       self.root_hash,
            "prev_batch_root": self.prev_batch_root,
            "signed_at":       self.signed_at,
            "signer_id":       self.signer_id,
            "signature":       self.signature,
        }


def build_batch_commitment(
    receipt_hashes: list[bytes],
    start_seq: int,
    signer: Signer,
    *,
    prev_batch_root: Optional[bytes] = None,
    signed_at: Optional[int] = None,
) -> BatchCommitment:
    """
    Build and sign a Merkle batch commitment over *receipt_hashes*.

    receipt_hashes: ordered list of SHA3-256 receipt body hashes.
    start_seq:      sequence number of the first receipt in the batch.
    """
    if not receipt_hashes:
        raise ValueError("Batch must contain at least one receipt hash")
    for rh in receipt_hashes:
        if len(rh) != 32:
            raise ValueError("Each receipt hash must be 32 bytes")

    if prev_batch_root is None:
        prev_batch_root = GENESIS_PREV_BATCH_ROOT
    if signed_at is None:
        signed_at = time.time_ns()

    tree = MerkleTree(receipt_hashes)
    root_hash = tree.root
    end_seq = start_seq + len(receipt_hashes) - 1

    batch_id_preimage = (
        start_seq.to_bytes(8, "big")
        + end_seq.to_bytes(8, "big")
        + root_hash
    )
    batch_id = _sha3(batch_id_preimage)

    commitment_dict: dict = {
        "batch_id":        batch_id,
        "start_seq":       start_seq,
        "end_seq":         end_seq,
        "root_hash":       root_hash,
        "prev_batch_root": prev_batch_root,
        "signed_at":       signed_at,
        "signer_id":       signer.signer_id,
        "signature":       bytes(64),
    }
    body = _canonical_body(commitment_dict)
    commitment_dict["signature"] = signer.sign(body)

    return BatchCommitment(
        batch_id=batch_id,
        start_seq=start_seq,
        end_seq=end_seq,
        root_hash=root_hash,
        prev_batch_root=prev_batch_root,
        signed_at=signed_at,
        signer_id=signer.signer_id,
        signature=commitment_dict["signature"],
        tree=tree,
    )


def encode_batch_commitment(commitment: BatchCommitment) -> bytes:
    return cbor2.dumps(commitment.to_dict(), canonical=True)


def decode_batch_commitment(data: bytes) -> dict:
    try:
        d = cbor2.loads(data)
    except Exception as exc:
        raise ValueError(f"CBOR decode failed: {exc}") from exc
    if not isinstance(d, dict):
        raise ValueError("Batch commitment must decode to a CBOR map")
    required = {
        "batch_id", "start_seq", "end_seq", "root_hash",
        "prev_batch_root", "signed_at", "signer_id", "signature",
    }
    missing = required - d.keys()
    if missing:
        raise ValueError(f"Missing batch commitment fields: {missing}")
    return d


def verify_batch_signature(commitment_dict: dict) -> bool:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        pub = Ed25519PublicKey.from_public_bytes(bytes(commitment_dict["signer_id"]))
        body = _canonical_body(commitment_dict)
        pub.verify(bytes(commitment_dict["signature"]), body)
        return True
    except Exception:
        return False
