"""
Task 1.4 acceptance tests — receipt chain validator.

Tamper-detection tests required by acceptance/phase_1.md:
  - Valid chain accepted
  - Single-byte tamper in a receipt body rejected
  - Receipt removed from the middle rejected
  - Receipt reordered rejected
  - Receipt re-signed with a different key rejected
  - Genesis receipt with non-zero prev_hash rejected
  - monotonic_ns going backwards rejected
  - Signer mismatch rejected (when expected_signer_id is provided)
  - DECODE_ERROR propagates chain-break to the following receipt
"""

import sys, os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', '..'))

import cbor2

from core.receipt.schema import (
    GENESIS_PREV_HASH,
    build_receipt,
    encode_receipt,
    decode_receipt,
    receipt_hash,
    canonical_body_bytes,
)
from core.receipt.chain import validate_chain, ViolationKind
from core.receipt.signer import SoftwareSigner
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


# ── Helpers ───────────────────────────────────────────────────────────────────

def _make_signer() -> SoftwareSigner:
    return SoftwareSigner(Ed25519PrivateKey.generate())


def _chain(n: int, signer: SoftwareSigner) -> list[bytes]:
    """Build a valid chain of n receipts."""
    receipts = []
    prev = GENESIS_PREV_HASH
    for i in range(n):
        r = build_receipt(
            prev_hash=prev,
            input_hash=bytes([i]) * 32,
            model_hash=bytes([0xAB] * 32),
            runtime_hash=bytes([0xCD] * 32),
            output_hash=bytes([0xEF] * 32),
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=bytes([i] * 16),
            timestamp_ns=1_000_000_000 + i * 1_000,
            monotonic_ns=500_000_000 + i * 1_000,
        )
        encoded = encode_receipt(r)
        receipts.append(encoded)
        prev = receipt_hash(r)
    return receipts


# ── Valid chain ───────────────────────────────────────────────────────────────

class TestValidChain:

    def test_empty_chain_valid(self):
        report = validate_chain([])
        assert report.valid
        assert report.receipt_count == 0

    def test_single_receipt_valid(self):
        signer = _make_signer()
        chain = _chain(1, signer)
        report = validate_chain(chain)
        assert report.valid, report.violations

    def test_five_receipt_chain_valid(self):
        signer = _make_signer()
        chain = _chain(5, signer)
        report = validate_chain(chain)
        assert report.valid, report.violations

    def test_twenty_receipt_chain_valid(self):
        signer = _make_signer()
        chain = _chain(20, signer)
        report = validate_chain(chain)
        assert report.valid, report.violations

    def test_valid_chain_with_expected_signer(self):
        signer = _make_signer()
        chain = _chain(5, signer)
        report = validate_chain(chain, expected_signer_id=signer.signer_id)
        assert report.valid, report.violations


# ── Tamper detection ──────────────────────────────────────────────────────────

class TestTamperDetection:

    def test_single_byte_flip_detected(self):
        signer = _make_signer()
        chain = _chain(3, signer)
        mid = bytearray(chain[1])
        mid[10] ^= 0xFF
        chain[1] = bytes(mid)
        report = validate_chain(chain)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert kinds & {
            ViolationKind.BAD_SIGNATURE,
            ViolationKind.BROKEN_CHAIN_LINK,
            ViolationKind.DECODE_ERROR,
        }, f"tamper not detected, violations: {report.violations}"

    def test_receipt_removed_from_middle_detected(self):
        signer = _make_signer()
        chain = _chain(5, signer)
        chain.pop(2)
        report = validate_chain(chain)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.BROKEN_CHAIN_LINK in kinds

    def test_receipt_reordered_detected(self):
        signer = _make_signer()
        chain = _chain(4, signer)
        chain[1], chain[2] = chain[2], chain[1]
        report = validate_chain(chain)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.BROKEN_CHAIN_LINK in kinds or ViolationKind.BAD_SIGNATURE in kinds

    def test_re_signed_with_different_key_detected(self):
        signer = _make_signer()
        chain = _chain(3, signer)
        other_signer = _make_signer()
        r_orig = decode_receipt(chain[1])
        body = canonical_body_bytes(r_orig)
        r_orig["signer_id"] = other_signer.signer_id
        r_orig["signature"] = other_signer.sign(body)
        chain[1] = encode_receipt(r_orig)
        report = validate_chain(chain)
        assert not report.valid

    def test_genesis_nonzero_prev_hash_detected(self):
        signer = _make_signer()
        chain = _chain(3, signer)
        r_genesis = decode_receipt(chain[0])
        r_genesis["prev_hash"] = bytes([0x01] * 32)
        body = canonical_body_bytes(r_genesis)
        r_genesis["signature"] = signer.sign(body)
        chain[0] = encode_receipt(r_genesis)
        report = validate_chain(chain)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.GENESIS_NONZERO_PREV in kinds

    def test_monotonic_ns_backwards_detected(self):
        signer = _make_signer()
        chain = _chain(3, signer)
        r0 = decode_receipt(chain[0])
        r1 = decode_receipt(chain[1])
        r1["monotonic_ns"] = r0["monotonic_ns"] - 1
        body = canonical_body_bytes(r1)
        r1["signature"] = signer.sign(body)
        chain[1] = encode_receipt(r1)
        report = validate_chain(chain)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.MONOTONIC_NS_REGRESSION in kinds

    def test_wrong_schema_version_detected(self):
        signer = _make_signer()
        r = build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=bytes(32),
            model_hash=bytes(32),
            runtime_hash=bytes(32),
            output_hash=bytes(32),
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=bytes(16),
            timestamp_ns=1_000,
            monotonic_ns=500,
        )
        encoded = encode_receipt(r)
        raw = cbor2.loads(encoded)
        raw["schema_version"] = 99
        bad = cbor2.dumps(raw, canonical=True)
        report = validate_chain([bad])
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.WRONG_SCHEMA_VERSION in kinds or ViolationKind.DECODE_ERROR in kinds

    def test_decode_error_marks_following_receipt_chain_broken(self):
        """A DECODE_ERROR at index N must produce BROKEN_CHAIN_LINK at index N+1,
        not silently skip the chain-link check."""
        signer = _make_signer()
        chain = _chain(4, signer)
        # Corrupt receipt[1] so it fails to decode
        chain[1] = b"\xff\xfe\xfd\xfc\xfb\xfa"
        report = validate_chain(chain)
        assert not report.valid
        violations_by_index = {v.index: v.kind for v in report.violations}
        assert 1 in violations_by_index
        assert violations_by_index[1] == ViolationKind.DECODE_ERROR
        # Receipt[2] must also be flagged — its chain link cannot be verified
        assert 2 in violations_by_index
        assert violations_by_index[2] == ViolationKind.BROKEN_CHAIN_LINK


# ── Signer enforcement ────────────────────────────────────────────────────────

class TestSignerEnforcement:

    def test_mismatched_signer_rejected_when_expected_provided(self):
        """A valid chain signed by key A must be rejected when expected_signer_id is key B."""
        signer_a = _make_signer()
        signer_b = _make_signer()
        chain = _chain(3, signer_a)
        report = validate_chain(chain, expected_signer_id=signer_b.signer_id)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.SIGNER_MISMATCH in kinds

    def test_forged_chain_accepted_without_expected_signer(self):
        """Without expected_signer_id, any self-consistent chain is valid —
        this confirms the parameter is mandatory for security-relevant callers."""
        forger = _make_signer()
        chain = _chain(5, forger)
        report = validate_chain(chain)
        assert report.valid  # passes — caller MUST supply expected_signer_id

    def test_forged_chain_rejected_with_expected_signer(self):
        """With expected_signer_id, a forged chain from a different key is rejected."""
        trusted = _make_signer()
        forger = _make_signer()
        forged_chain = _chain(5, forger)
        report = validate_chain(forged_chain, expected_signer_id=trusted.signer_id)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.SIGNER_MISMATCH in kinds

    def test_mixed_signers_in_chain_detected(self):
        """A chain where one receipt is signed by a different key is detected."""
        signer = _make_signer()
        intruder = _make_signer()
        chain = _chain(4, signer)
        # Replace receipt[2] with one signed by the intruder but chained correctly
        r2 = decode_receipt(chain[2])
        r2["signer_id"] = intruder.signer_id
        body = canonical_body_bytes(r2)
        r2["signature"] = intruder.sign(body)
        chain[2] = encode_receipt(r2)
        # Without enforcement — not caught (signature valid for intruder's own key,
        # but chain link to [3] is broken because body changed)
        # With enforcement — SIGNER_MISMATCH caught regardless
        report = validate_chain(chain, expected_signer_id=signer.signer_id)
        assert not report.valid
        kinds = {v.kind for v in report.violations}
        assert ViolationKind.SIGNER_MISMATCH in kinds
