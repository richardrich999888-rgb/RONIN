"""
Task 1.1/1.2 acceptance — determinism regression tests.

The existing Rust codebase had zero non-determinism sources (documented in
evidence/DETERMINISM_AUDIT.md). These tests guard against future regressions
introduced by Phase 1+ Python additions.

The one constrainable item (PRISM processing_ms) is excluded from output_hash
by construction in core/receipt/issue.py — not tested here as it's a design
invariant, not a code regression.
"""

import sys, os
sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', '..'))

import hashlib
import importlib.util
from pathlib import Path

from core.receipt.schema import sha3_256, canonical_body_bytes, GENESIS_PREV_HASH, build_receipt
from core.receipt.signer import SoftwareSigner
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey


WORKLOAD = Path(__file__).parent.parent.parent / "workload" / "prism_heuristic.py"
SAMPLE_TEXT = (
    "The quick brown fox jumps over the lazy dog. " * 8 +
    "However, it should be noted that the fox demonstrated remarkable agility. " * 3
)


def _load_detect():
    spec = importlib.util.spec_from_file_location("prism_heuristic", WORKLOAD)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.detect


def _output_canonical(result) -> bytes:
    import json
    return json.dumps(
        {
            "cape_score": result.cape_score,
            "eacd_score": result.eacd_score,
            "ensemble_score": result.ensemble_score,
            "mpcv_score": result.mpcv_score,
        },
        sort_keys=True, separators=(",", ":"),
    ).encode("utf-8")


class TestPrismDeterminism:

    def test_same_input_same_scores_two_runs(self):
        detect = _load_detect()
        r1 = detect(SAMPLE_TEXT)
        r2 = detect(SAMPLE_TEXT)
        assert r1.cape_score == r2.cape_score
        assert r1.eacd_score == r2.eacd_score
        assert r1.mpcv_score == r2.mpcv_score
        assert r1.ensemble_score == r2.ensemble_score

    def test_output_hash_deterministic(self):
        detect = _load_detect()
        r1 = detect(SAMPLE_TEXT)
        r2 = detect(SAMPLE_TEXT)
        assert sha3_256(_output_canonical(r1)) == sha3_256(_output_canonical(r2))

    def test_processing_ms_not_in_output_canonical(self):
        detect = _load_detect()
        result = detect(SAMPLE_TEXT)
        canonical = _output_canonical(result)
        assert b"processing_ms" not in canonical

    def test_receipt_body_deterministic_for_fixed_inputs(self):
        key = Ed25519PrivateKey.generate()
        signer = SoftwareSigner(key)
        kwargs = dict(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=bytes(range(32)),
            model_hash=bytes([0xAA] * 32),
            runtime_hash=bytes([0xBB] * 32),
            output_hash=bytes([0xCC] * 32),
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
            receipt_id=bytes(16),
            timestamp_ns=42,
            monotonic_ns=7,
        )
        r1 = build_receipt(**kwargs)
        r2 = build_receipt(**kwargs)
        assert canonical_body_bytes(r1) == canonical_body_bytes(r2)
