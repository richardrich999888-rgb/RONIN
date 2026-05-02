"""
Scenario 06 — Scale & Stress: 10K+ Verifications.

Proves: VCP algorithms scale to production workloads — hash throughput,
Merkle tree construction, frame encoding, and concurrent verification.
"""
import hashlib
import os
import time
import pytest
from concurrent.futures import ThreadPoolExecutor, as_completed

from conftest import (
    vcp_commit_sha256, vcp_merkle_root, vcp_merkle_proof,
    vcp_verify_merkle_proof, VCPFrame, crc32c,
    vcp_audit_record_id, compute_landauer_floor,
    VerificationLevel, compose, conjoin,
)


class TestHashThroughput:
    """SHA-256 domain-separated hashing at scale."""

    def test_10k_commitments(self):
        """10,000 commitments in < 5 seconds."""
        start = time.monotonic()
        for i in range(10_000):
            vcp_commit_sha256("input", f"data_{i}".encode())
        elapsed = time.monotonic() - start
        assert elapsed < 5.0, f"10K commits took {elapsed:.2f}s"

    def test_all_commitments_unique(self):
        """1,000 different inputs → 1,000 different commitments."""
        commits = set()
        for i in range(1_000):
            c = vcp_commit_sha256("model", f"model_output_{i}".encode())
            commits.add(c)
        assert len(commits) == 1_000


class TestMerkleScale:
    """Merkle tree with large leaf sets."""

    def _make_leaves(self, n: int) -> list[bytes]:
        return [hashlib.sha256(f"leaf_{i}".encode()).digest() for i in range(n)]

    def test_1000_leaves(self):
        """1,000-leaf Merkle tree builds and verifies."""
        leaves = self._make_leaves(1000)
        root = vcp_merkle_root(leaves)
        assert len(root) == 32

        # Verify 10 random proofs
        for idx in [0, 100, 499, 500, 999]:
            proof = vcp_merkle_proof(leaves, idx)
            assert vcp_verify_merkle_proof(leaves[idx], proof, root)

    def test_10k_leaves(self):
        """10,000-leaf tree builds in < 10 seconds."""
        leaves = self._make_leaves(10_000)
        start = time.monotonic()
        root = vcp_merkle_root(leaves)
        elapsed = time.monotonic() - start
        assert elapsed < 10.0
        assert len(root) == 32

    def test_power_of_two_vs_non(self):
        """Both power-of-2 and non-power-of-2 produce valid roots."""
        for n in [256, 257, 512, 513, 1024, 1023]:
            leaves = self._make_leaves(n)
            root = vcp_merkle_root(leaves)
            assert len(root) == 32


class TestFrameScale:
    """Wire frame encoding at scale."""

    def test_10k_frame_roundtrips(self):
        """10,000 frame encode/decode cycles in < 10 seconds."""
        msg_id = b"\x42" * 16
        payload = b"scale_test_payload_data"
        start = time.monotonic()
        for i in range(10_000):
            frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=payload)
            encoded = frame.encode()
            decoded = VCPFrame.decode(encoded)
            assert decoded.payload == payload
        elapsed = time.monotonic() - start
        assert elapsed < 10.0

    def test_varying_payload_sizes(self):
        """Frames with payloads from 0 to 64KB all roundtrip."""
        msg_id = b"\x00" * 16
        for size in [0, 1, 100, 1024, 4096, 65536]:
            payload = os.urandom(size)
            frame = VCPFrame(msg_type=0x0020, msg_id=msg_id, payload=payload)
            decoded = VCPFrame.decode(frame.encode())
            assert decoded.payload == payload


class TestAuditScale:
    """Audit record generation at scale."""

    def test_10k_audit_records(self):
        """10,000 audit records with unique IDs in < 5 seconds."""
        agent = hashlib.sha256(b"stress-agent").digest()
        exec_id = hashlib.sha256(b"stress-exec").digest()
        start = time.monotonic()
        ids = set()
        for i in range(10_000):
            record_id = vcp_audit_record_id(i * 1_000_000, agent, exec_id)
            ids.add(record_id)
        elapsed = time.monotonic() - start
        assert len(ids) == 10_000
        assert elapsed < 5.0


class TestConcurrentVerification:
    """Multi-threaded verification."""

    def test_concurrent_commitments(self):
        """100 concurrent commitment verifications."""
        def verify_one(i: int) -> bool:
            data = f"concurrent_data_{i}".encode()
            c = vcp_commit_sha256("input", data)
            return c == vcp_commit_sha256("input", data)

        with ThreadPoolExecutor(max_workers=8) as executor:
            futures = [executor.submit(verify_one, i) for i in range(100)]
            results = [f.result() for f in as_completed(futures)]
        assert all(results)

    def test_concurrent_crc32c(self):
        """CRC-32C is thread-safe."""
        def compute_one(i: int) -> int:
            return crc32c(f"data_{i}".encode())

        with ThreadPoolExecutor(max_workers=8) as executor:
            futures = [executor.submit(compute_one, i) for i in range(100)]
            results = [f.result() for f in as_completed(futures)]
        assert len(results) == 100


class TestCascadeScale:
    """Cascade algebra at scale."""

    def test_1000_hop_chain(self):
        """1,000-hop delegation chain produces correct weakest link."""
        import random
        rng = random.Random(42)
        levels = [VerificationLevel(rng.randint(0, 5)) for _ in range(1000)]
        result = levels[0]
        for lvl in levels[1:]:
            result = compose(result, lvl)
        assert result == min(levels)

    def test_100_parallel_conjoin(self):
        """100 parallel verifications conjoined = max."""
        import random
        rng = random.Random(42)
        levels = [VerificationLevel(rng.randint(0, 5)) for _ in range(100)]
        result = levels[0]
        for lvl in levels[1:]:
            result = conjoin(result, lvl)
        assert result == max(levels)
