"""
Receipt chain validator — Phase 1.

Validates a sequence of CBOR-encoded receipts against the v1 schema:
  1. Genesis receipt prev_hash == bytes(32).
  2. Each receipt's prev_hash == SHA3-256 of previous canonical body.
  3. Every signature verifies against embedded signer_id.
  4. monotonic_ns is non-decreasing.
  5. schema_version == 1 for every receipt.
  6. All receipts are signed by the expected signer (when expected_signer_id is provided).

Validation is exhaustive: all receipts are checked and all violations reported.
"""

from dataclasses import dataclass, field
from enum import Enum, auto
from typing import Optional

from .schema import decode_receipt, canonical_body_bytes, receipt_hash, GENESIS_PREV_HASH
from .signer import verify_detached


class ViolationKind(Enum):
    GENESIS_NONZERO_PREV = auto()       # genesis receipt has non-zero prev_hash
    BROKEN_CHAIN_LINK = auto()          # prev_hash does not match predecessor body hash
    BAD_SIGNATURE = auto()              # signature fails Ed25519 verification
    MONOTONIC_NS_REGRESSION = auto()    # monotonic_ns decreased
    WRONG_SCHEMA_VERSION = auto()       # schema_version != 1
    DECODE_ERROR = auto()               # CBOR decode / schema validation failed
    SIGNER_MISMATCH = auto()            # signer_id does not match expected trusted signer


@dataclass
class ChainViolation:
    index: int
    kind: ViolationKind
    detail: str


@dataclass
class ChainReport:
    valid: bool
    receipt_count: int
    violations: list[ChainViolation] = field(default_factory=list)

    def first_violation(self) -> Optional[ChainViolation]:
        return self.violations[0] if self.violations else None


def validate_chain(
    encoded_receipts: list[bytes],
    expected_signer_id: Optional[bytes] = None,
) -> ChainReport:
    """
    Validate a sequence of CBOR-encoded receipts.

    expected_signer_id: if provided (raw 32-byte Ed25519 public key), every receipt's
        signer_id must match exactly. Without this, any key can produce a chain that
        validates — callers that care about trust MUST supply this parameter.

    Returns a ChainReport. valid=True only when violations is empty.
    Validation is exhaustive: all receipts are checked, all violations reported.
    """
    violations: list[ChainViolation] = []
    prev_body_hash: Optional[bytes] = None
    prev_monotonic_ns: Optional[int] = None
    prev_decode_failed: bool = False

    decoded: list[Optional[dict]] = []
    for i, raw in enumerate(encoded_receipts):
        try:
            r = decode_receipt(raw)
            decoded.append(r)
        except ValueError as exc:
            violations.append(ChainViolation(i, ViolationKind.DECODE_ERROR, str(exc)))
            decoded.append(None)

    for i, receipt in enumerate(decoded):
        if receipt is None:
            # Previous receipt failed to decode; we cannot compute a hash for it.
            # Mark that the following receipt's chain link cannot be verified.
            prev_decode_failed = True
            prev_body_hash = None
            prev_monotonic_ns = None
            continue

        # Check 5: schema_version
        if receipt["schema_version"] != 1:
            violations.append(ChainViolation(
                i, ViolationKind.WRONG_SCHEMA_VERSION,
                f"schema_version={receipt['schema_version']}, expected 1",
            ))

        # Check 6: signer identity (only when caller supplies expected_signer_id)
        if expected_signer_id is not None and receipt["signer_id"] != expected_signer_id:
            violations.append(ChainViolation(
                i, ViolationKind.SIGNER_MISMATCH,
                f"signer_id mismatch at index {i}: "
                f"got {receipt['signer_id'].hex()[:16]}… "
                f"expected {expected_signer_id.hex()[:16]}…",
            ))

        # Check 1 / 2: chain linkage
        if i == 0:
            if receipt["prev_hash"] != GENESIS_PREV_HASH:
                violations.append(ChainViolation(
                    i, ViolationKind.GENESIS_NONZERO_PREV,
                    "genesis receipt prev_hash must be 32 zero bytes",
                ))
        else:
            if prev_decode_failed:
                # The predecessor receipt was undecipherable; we cannot compute its body
                # hash, so we cannot verify this receipt's chain link. Report it.
                violations.append(ChainViolation(
                    i, ViolationKind.BROKEN_CHAIN_LINK,
                    f"cannot verify chain link at index {i}: "
                    f"predecessor (index {i-1}) failed to decode",
                ))
            elif prev_body_hash is not None and receipt["prev_hash"] != prev_body_hash:
                violations.append(ChainViolation(
                    i, ViolationKind.BROKEN_CHAIN_LINK,
                    f"prev_hash mismatch at index {i}: "
                    f"stored={receipt['prev_hash'].hex()[:16]}… "
                    f"expected={prev_body_hash.hex()[:16]}…",
                ))

        # Check 3: signature
        body = canonical_body_bytes(receipt)
        if not verify_detached(receipt["signer_id"], body, receipt["signature"]):
            violations.append(ChainViolation(
                i, ViolationKind.BAD_SIGNATURE,
                f"Ed25519 signature verification failed at index {i}",
            ))

        # Check 4: monotonic_ns non-decreasing
        if prev_monotonic_ns is not None and receipt["monotonic_ns"] < prev_monotonic_ns:
            violations.append(ChainViolation(
                i, ViolationKind.MONOTONIC_NS_REGRESSION,
                f"monotonic_ns went backwards: {receipt['monotonic_ns']} < {prev_monotonic_ns}",
            ))

        prev_decode_failed = False
        prev_body_hash = receipt_hash(receipt)
        prev_monotonic_ns = receipt["monotonic_ns"]

    return ChainReport(
        valid=len(violations) == 0,
        receipt_count=len(encoded_receipts),
        violations=violations,
    )
