"""
Benchmarks — VCP Algorithm Throughput.

Measures operations per second for core VCP algorithms.
These are not pass/fail tests but performance benchmarks.
"""
import hashlib
import os
import time
import pytest

from conftest import (
    vcp_commit_sha256, vcp_merkle_root, vcp_merkle_proof,
    vcp_verify_merkle_proof, VCPFrame, crc32c,
    vcp_audit_record_id, compute_landauer_floor,
    compute_ml_ceiling, compute_bekenstein_bound,
    compute_decay_factor, DecayConfig, DecayType,
    compose, conjoin, VerificationLevel,
)


def _benchmark(func, iterations: int, label: str) -> float:
    """Run func() for iterations and return ops/sec."""
    start = time.monotonic()
    for _ in range(iterations):
        func()
    elapsed = time.monotonic() - start
    ops_sec = iterations / elapsed if elapsed > 0 else float("inf")
    # Print for benchmark visibility
    print(f"\n  BENCH {label}: {ops_sec:,.0f} ops/sec ({elapsed:.3f}s for {iterations:,} iterations)")
    return ops_sec


class TestCommitmentBenchmark:
    def test_sha256_commitment_throughput(self):
        """Domain-separated SHA-256 commitment throughput."""
        data = b"benchmark_payload_64_bytes_long_for_realistic_measurement__pad__"
        ops = _benchmark(
            lambda: vcp_commit_sha256("input", data),
            50_000,
            "SHA-256 commitment",
        )
        assert ops > 1_000  # At least 1K ops/sec

    def test_commitment_verification_throughput(self):
        data = b"verification_benchmark"
        expected = vcp_commit_sha256("model", data)
        ops = _benchmark(
            lambda: vcp_commit_sha256("model", data) == expected,
            50_000,
            "Commitment verification",
        )
        assert ops > 1_000


class TestMerkleBenchmark:
    def test_merkle_build_1000_leaves(self):
        leaves = [hashlib.sha256(f"leaf_{i}".encode()).digest() for i in range(1000)]
        ops = _benchmark(
            lambda: vcp_merkle_root(leaves),
            100,
            "Merkle root (1000 leaves)",
        )
        assert ops > 1

    def test_merkle_proof_verify(self):
        leaves = [hashlib.sha256(f"leaf_{i}".encode()).digest() for i in range(256)]
        root = vcp_merkle_root(leaves)
        proof = vcp_merkle_proof(leaves, 42)
        ops = _benchmark(
            lambda: vcp_verify_merkle_proof(leaves[42], proof, root),
            10_000,
            "Merkle proof verify",
        )
        assert ops > 1_000


class TestFrameBenchmark:
    def test_frame_encode_throughput(self):
        msg_id = b"\x42" * 16
        payload = os.urandom(256)
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=payload)
        ops = _benchmark(
            lambda: frame.encode(),
            50_000,
            "Frame encode (256B payload)",
        )
        assert ops > 1_000

    def test_frame_roundtrip_throughput(self):
        msg_id = b"\x42" * 16
        payload = os.urandom(256)
        frame = VCPFrame(msg_type=0x0001, msg_id=msg_id, payload=payload)
        encoded = frame.encode()
        ops = _benchmark(
            lambda: VCPFrame.decode(frame.encode()),
            20_000,
            "Frame roundtrip (256B)",
        )
        assert ops > 500


class TestCRC32CBenchmark:
    def test_crc32c_small(self):
        data = b"small_data_crc_bench"
        ops = _benchmark(
            lambda: crc32c(data),
            100_000,
            "CRC-32C (20B)",
        )
        assert ops > 10_000

    def test_crc32c_1kb(self):
        data = os.urandom(1024)
        ops = _benchmark(
            lambda: crc32c(data),
            50_000,
            "CRC-32C (1KB)",
        )
        assert ops > 1_000


class TestPhysicsBenchmark:
    def test_landauer_throughput(self):
        ops = _benchmark(
            lambda: compute_landauer_floor(10**15, 340.0),
            100_000,
            "Landauer floor",
        )
        assert ops > 10_000

    def test_ml_ceiling_throughput(self):
        ops = _benchmark(
            lambda: compute_ml_ceiling(100.0),
            100_000,
            "ML ceiling",
        )
        assert ops > 10_000


class TestAlgebraBenchmark:
    def test_compose_chain_throughput(self):
        levels = [VerificationLevel(i % 6) for i in range(100)]

        def chain():
            r = levels[0]
            for lv in levels[1:]:
                r = compose(r, lv)
            return r

        ops = _benchmark(chain, 10_000, "Compose chain (100 hops)")
        assert ops > 100

    def test_decay_throughput(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=3600.0, lambda_param=0.001)
        ops = _benchmark(
            lambda: compute_decay_factor(cfg, 1800.0),
            100_000,
            "Exponential decay",
        )
        assert ops > 10_000
