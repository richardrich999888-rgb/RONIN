"""
tests/log/test_append_only_log.py — Task 2.2 acceptance tests.

Checks:
  - 10,000-receipt round trip.
  - Crash injection mid-append leaves a recoverable log; recovery yields a
    valid prefix; chain validator confirms the prefix.
  - Tampering with any byte in a log file invalidates the chain (detected by
    chain_validator comparing stored hashes against recovered content).
  - Log files are under var/log/receipts/YYYY/MM/DD/ with deterministic names.
  - Signed daily head pointer exists and verifies.
"""

from __future__ import annotations

import hashlib
import os
import struct
from datetime import date
from pathlib import Path

import pytest

from core.identity import load_or_create_software_key
from core.log.appender import LogAppender, recover_log, read_log, _log_filename, _log_dir
from core.log.head import (
    build_head_pointer,
    encode_head_pointer,
    read_head_pointer,
    verify_head_pointer,
    write_head_pointer,
)
from core.receipt.chain import validate_chain
from core.receipt.schema import (
    GENESIS_PREV_HASH,
    build_receipt,
    encode_receipt,
    receipt_hash,
)


_DAY = date(2026, 5, 2)  # fixed test date — no wall-clock dependency
_DUMMY32 = bytes(32)


def _make_chain(signer, count: int) -> tuple[list[bytes], list[bytes]]:
    """Return (encoded_receipts, receipt_hashes) for a chain of *count* receipts."""
    encoded = []
    hashes = []
    prev = GENESIS_PREV_HASH
    ts = 1_000_000_000
    mono = 1_000_000_000
    for i in range(count):
        r = build_receipt(
            prev_hash=prev,
            input_hash=hashlib.sha3_256(str(i).encode()).digest(),
            model_hash=_DUMMY32,
            runtime_hash=_DUMMY32,
            output_hash=_DUMMY32,
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=i.to_bytes(16, "big"),
            timestamp_ns=ts + i,
            monotonic_ns=mono + i,
        )
        enc = encode_receipt(r)
        encoded.append(enc)
        hashes.append(receipt_hash(r))
        prev = hashes[-1]
    return encoded, hashes


# ── Deterministic file naming ────────────────────────────────────────────────

class TestFileNaming:
    def test_log_filename_format(self):
        assert _log_filename(date(2026, 5, 2)) == "20260502_receipts.log"

    def test_log_dir_structure(self, tmp_path):
        expected = tmp_path / "2026" / "05" / "02"
        assert _log_dir(tmp_path, date(2026, 5, 2)) == expected

    def test_appender_creates_correct_path(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded = encode_receipt(build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=_DUMMY32, model_hash=_DUMMY32,
            runtime_hash=_DUMMY32, output_hash=_DUMMY32,
            signer_id=signer.signer_id, sign_fn=signer.sign,
            receipt_id=bytes(16), timestamp_ns=1, monotonic_ns=1,
        ))
        with LogAppender(tmp_path) as log:
            log.append(encoded, day=_DAY)
        expected = tmp_path / "2026" / "05" / "02" / "20260502_receipts.log"
        assert expected.exists()


# ── Round-trip ────────────────────────────────────────────────────────────────

class TestRoundTrip:
    def test_100_receipts(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 100)
        with LogAppender(tmp_path) as log:
            for enc in encoded:
                log.append(enc, day=_DAY)
        entries = read_log(tmp_path, _DAY)
        assert len(entries) == 100
        for i, entry in enumerate(entries):
            assert entry.data == encoded[i]

    def test_10000_receipts(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 10_000)
        with LogAppender(tmp_path) as log:
            for enc in encoded:
                log.append(enc, day=_DAY)
        entries = read_log(tmp_path, _DAY)
        assert len(entries) == 10_000

    def test_sequence_numbers(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 50)
        with LogAppender(tmp_path) as log:
            for i, enc in enumerate(encoded):
                seq = log.append(enc, day=_DAY)
                assert seq == i

    def test_chain_validates_after_round_trip(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 200)
        with LogAppender(tmp_path) as log:
            for enc in encoded:
                log.append(enc, day=_DAY)
        entries = read_log(tmp_path, _DAY)
        report = validate_chain([e.data for e in entries], expected_signer_id=signer.signer_id)
        assert report.valid, report.violations


# ── Crash injection ───────────────────────────────────────────────────────────

class TestCrashRecovery:
    def test_partial_tail_dropped(self, tmp_path):
        """Simulate a crash after writing the length prefix but before the body."""
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 5)

        log_dir = _log_dir(tmp_path, _DAY)
        log_dir.mkdir(parents=True, exist_ok=True)
        log_path = log_dir / _log_filename(_DAY)

        # Write 5 complete records, then inject a partial record.
        with open(log_path, "wb") as fh:
            for enc in encoded:
                fh.write(struct.pack(">I", len(enc)) + enc)
            # Partial: write the length prefix of a 6th record but only
            # half the body — simulates crash mid-write.
            sixth = encoded[0]  # any bytes
            fh.write(struct.pack(">I", len(sixth)))
            fh.write(sixth[: len(sixth) // 2])  # half body only

        entries = recover_log(log_path)
        assert len(entries) == 5  # partial tail dropped

    def test_partial_length_prefix_dropped(self, tmp_path):
        """Simulate crash after writing only 2 of 4 length-prefix bytes."""
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 3)

        log_dir = _log_dir(tmp_path, _DAY)
        log_dir.mkdir(parents=True, exist_ok=True)
        log_path = log_dir / _log_filename(_DAY)

        with open(log_path, "wb") as fh:
            for enc in encoded:
                fh.write(struct.pack(">I", len(enc)) + enc)
            fh.write(b"\x00\x00")  # partial length prefix

        entries = recover_log(log_path)
        assert len(entries) == 3

    def test_recovery_prefix_validates(self, tmp_path):
        """The valid prefix recovered after a crash passes chain validation."""
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 10)

        log_dir = _log_dir(tmp_path, _DAY)
        log_dir.mkdir(parents=True, exist_ok=True)
        log_path = log_dir / _log_filename(_DAY)

        with open(log_path, "wb") as fh:
            for enc in encoded:
                fh.write(struct.pack(">I", len(enc)) + enc)
            # Inject partial tail.
            junk = encoded[0]
            fh.write(struct.pack(">I", len(junk)) + junk[:10])

        entries = recover_log(log_path)
        assert len(entries) == 10
        report = validate_chain([e.data for e in entries], expected_signer_id=signer.signer_id)
        assert report.valid, report.violations


# ── Tamper detection ──────────────────────────────────────────────────────────

class TestTamperDetection:
    def test_flip_byte_in_log_invalidates_chain(self, tmp_path):
        """Flipping one byte in a log file must make chain validation fail."""
        signer = load_or_create_software_key(tmp_path / "k.pem")
        encoded, _ = _make_chain(signer, 5)

        with LogAppender(tmp_path) as log:
            for enc in encoded:
                log.append(enc, day=_DAY)

        log_path = _log_dir(tmp_path, _DAY) / _log_filename(_DAY)
        data = bytearray(log_path.read_bytes())

        # Flip a byte in the body of the second record (skip past the first
        # length prefix + body, then flip a byte well inside the second body).
        first_len = struct.unpack(">I", data[:4])[0]
        target_offset = 4 + first_len + 4 + 10  # inside second record body
        data[target_offset] ^= 0xFF
        log_path.write_bytes(bytes(data))

        entries = recover_log(log_path)
        report = validate_chain([e.data for e in entries], expected_signer_id=signer.signer_id)
        assert not report.valid


# ── Head pointer ─────────────────────────────────────────────────────────────

class TestHeadPointer:
    def test_build_and_verify(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        _, hashes = _make_chain(signer, 10)
        head = build_head_pointer(_DAY, hashes, signer, timestamp_ns=1)
        assert verify_head_pointer(head)

    def test_head_receipt_count(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        _, hashes = _make_chain(signer, 7)
        head = build_head_pointer(_DAY, hashes, signer, timestamp_ns=1)
        assert head["receipt_count"] == 7

    def test_head_latest_hash(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        _, hashes = _make_chain(signer, 4)
        head = build_head_pointer(_DAY, hashes, signer, timestamp_ns=1)
        assert head["latest_hash"] == hashes[-1]

    def test_write_read_round_trip(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        _, hashes = _make_chain(signer, 5)
        head = build_head_pointer(_DAY, hashes, signer, timestamp_ns=1)
        write_head_pointer(head, tmp_path, _DAY)
        loaded = read_head_pointer(tmp_path, _DAY)
        assert loaded is not None
        assert verify_head_pointer(loaded)
        assert loaded["receipt_count"] == 5

    def test_tampered_head_fails_verify(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        _, hashes = _make_chain(signer, 3)
        head = build_head_pointer(_DAY, hashes, signer, timestamp_ns=1)
        head["receipt_count"] = 999  # tamper
        assert not verify_head_pointer(head)

    def test_empty_hashes_raises(self, tmp_path):
        signer = load_or_create_software_key(tmp_path / "k.pem")
        with pytest.raises(ValueError):
            build_head_pointer(_DAY, [], signer)
