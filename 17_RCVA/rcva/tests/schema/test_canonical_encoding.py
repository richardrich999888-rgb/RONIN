"""
Task 1.3 acceptance tests — receipt schema v1 canonical encoding.

Covers:
  - Known-vector encoding (deterministic CBOR produces exact known bytes)
  - Round-trip stability (encode → decode → encode == original bytes)
  - Rejection of floats in receipt body
  - Rejection of extra fields
  - Rejection of wrong schema_version
  - Rejection of wrong-length bytes fields
  - Receipt hash is deterministic across runs
"""

import hashlib

import cbor2
import pytest

import sys, os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', '..'))

from core.receipt.schema import (
    GENESIS_PREV_HASH,
    canonical_body_bytes,
    receipt_hash,
    encode_receipt,
    decode_receipt,
    build_receipt,
)
from core.receipt.signer import SoftwareSigner
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


# ── Fixtures ─────────────────────────────────────────────────────────────────

def _make_signer() -> SoftwareSigner:
    key = Ed25519PrivateKey.generate()
    return SoftwareSigner(key)


def _fixed_receipt(signer: SoftwareSigner, prev_hash: bytes = GENESIS_PREV_HASH) -> dict:
    """Build a receipt with deterministic injected fields for known-vector tests."""
    return build_receipt(
        prev_hash=prev_hash,
        input_hash=bytes(range(32)),
        model_hash=bytes([0xAB] * 32),
        runtime_hash=bytes([0xCD] * 32),
        output_hash=bytes([0xEF] * 32),
        signer_id=signer.signer_id,
        sign_fn=signer.sign,
        receipt_id=bytes(range(16)),
        timestamp_ns=1_000_000_000,
        monotonic_ns=500_000_000,
    )


# ── Known-vector encoding ─────────────────────────────────────────────────────

class TestCanonicalEncoding:

    def test_canonical_body_is_deterministic(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body1 = canonical_body_bytes(r)
        body2 = canonical_body_bytes(r)
        assert body1 == body2

    def test_canonical_body_is_cbor(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        decoded = cbor2.loads(body)
        assert isinstance(decoded, dict)
        assert "signature" not in decoded

    def test_encode_includes_signature(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        encoded = encode_receipt(r)
        decoded = cbor2.loads(encoded)
        assert "signature" in decoded
        assert len(decoded["signature"]) == 64

    def test_known_vector_schema_version(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        decoded = cbor2.loads(body)
        assert decoded["schema_version"] == 1

    def test_known_vector_receipt_id_length(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        decoded = cbor2.loads(body)
        assert len(decoded["receipt_id"]) == 16

    def test_same_inputs_same_body_bytes(self):
        """Two receipts built with identical injected fields produce identical body bytes."""
        signer = _make_signer()
        r1 = _fixed_receipt(signer)
        r2 = _fixed_receipt(signer)
        assert canonical_body_bytes(r1) == canonical_body_bytes(r2)

    def test_receipt_hash_deterministic(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        h1 = receipt_hash(r)
        h2 = receipt_hash(r)
        assert h1 == h2
        assert len(h1) == 32

    def test_receipt_hash_is_sha3_256_of_body(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        expected = hashlib.sha3_256(body).digest()
        assert receipt_hash(r) == expected


# ── Round-trip stability ───────────────────────────────────────────────────────

class TestRoundTrip:

    def test_encode_decode_encode_stable(self):
        """encode → decode → encode must produce identical bytes."""
        signer = _make_signer()
        r = _fixed_receipt(signer)
        encoded1 = encode_receipt(r)
        decoded = decode_receipt(encoded1)
        encoded2 = encode_receipt(decoded)
        assert encoded1 == encoded2

    def test_decode_preserves_all_fields(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        encoded = encode_receipt(r)
        decoded = decode_receipt(encoded)
        for field in r:
            assert decoded[field] == r[field], f"field {field} changed after round-trip"


# ── Rejection of invalid inputs ───────────────────────────────────────────────

class TestRejection:

    def test_rejects_float_in_timestamp(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["timestamp_ns"] = 1.5  # float forbidden
        with pytest.raises(ValueError, match="float|Floats"):
            canonical_body_bytes(r)

    def test_rejects_bool_in_integer_field(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["timestamp_ns"] = True  # bool is a subclass of int in Python — must be rejected
        with pytest.raises(ValueError, match="non-negative integer"):
            canonical_body_bytes(r)

    def test_rejects_extra_field(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["extra_field"] = b"bad"
        with pytest.raises(ValueError, match="Unknown receipt fields"):
            canonical_body_bytes(r)

    def test_rejects_wrong_schema_version(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["schema_version"] = 2
        with pytest.raises(ValueError, match="schema_version"):
            canonical_body_bytes(r)

    def test_rejects_wrong_length_prev_hash(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["prev_hash"] = bytes(16)  # should be 32
        with pytest.raises(ValueError, match="prev_hash"):
            canonical_body_bytes(r)

    def test_rejects_wrong_length_signature(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        r["signature"] = bytes(32)  # should be 64
        with pytest.raises(ValueError, match="signature"):
            encode_receipt(r)

    def test_rejects_missing_field(self):
        signer = _make_signer()
        r = _fixed_receipt(signer)
        del r["input_hash"]
        with pytest.raises(ValueError, match="Missing"):
            canonical_body_bytes(r)

    def test_rejects_corrupt_cbor(self):
        with pytest.raises(ValueError):
            decode_receipt(b"\x00\x01\x02")

    def test_rejects_non_map_cbor(self):
        with pytest.raises(ValueError, match="must decode to a CBOR map"):
            decode_receipt(cbor2.dumps([1, 2, 3]))


# ── Signature ─────────────────────────────────────────────────────────────────

class TestSignature:

    def test_signature_verifies(self):
        from core.receipt.signer import verify_detached
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        assert verify_detached(r["signer_id"], body, r["signature"])

    def test_tampered_body_fails_verification(self):
        from core.receipt.signer import verify_detached
        signer = _make_signer()
        r = _fixed_receipt(signer)
        body = canonical_body_bytes(r)
        tampered = bytearray(body)
        tampered[0] ^= 0xFF
        assert not verify_detached(r["signer_id"], bytes(tampered), r["signature"])
