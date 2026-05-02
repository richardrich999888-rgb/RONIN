"""
Task 1.5 acceptance tests — replay harness.

Invokes the replay CLI as a subprocess so exit codes and stdout are tested
exactly as an external evaluator would use them.  No mocking of internal paths.

Acceptance criteria (acceptance/phase_1.md Task 1.5):
  - replay <receipt> <input> <model> on a fresh receipt → {"result":"ok"}, exit 0
  - tampered input                                      → {"result":"mismatch","reason":"input_hash"}, exit 1
  - modified model file                                 → {"result":"mismatch","reason":"model_hash"}, exit 1
  - wrong runtime_hash in receipt                       → {"result":"refused","reason":"runtime_mismatch"}, exit 2
  - corrupt receipt CBOR                                → {"result":"error",...}, exit 3
  - wrong argument count                                → exit 3 (usage error)
  - runtime check occurs BEFORE inference (refused, not mismatch)
"""

import json
import os
import subprocess
import sys
from pathlib import Path

# ── Paths ────────────────────────────────────────────────────────────────────

RCVA_ROOT = Path(__file__).parent.parent.parent
REPLAY    = RCVA_ROOT / "replay"
MODEL     = RCVA_ROOT / "workload" / "prism_heuristic.py"
RUNTIME_REQ = RCVA_ROOT / "runtime" / "reference" / "requirements.txt"

SAMPLE_TEXT = (
    "The quick brown fox jumps over the lazy dog. " * 8 +
    "However, it should be noted that the fox demonstrated remarkable agility. " * 3
)


# ── Helpers ───────────────────────────────────────────────────────────────────

def _run_replay(receipt_path, input_path, model_path, extra_env=None):
    """Run the replay CLI, return (stdout_text, returncode)."""
    env = os.environ.copy()
    if extra_env:
        env.update(extra_env)
    proc = subprocess.run(
        [sys.executable, str(REPLAY),
         str(receipt_path), str(input_path), str(model_path)],
        capture_output=True, text=True, cwd=str(RCVA_ROOT), env=env,
    )
    return proc.stdout.strip(), proc.returncode


def _issue_receipt(text: str, tmp: Path) -> tuple[Path, Path]:
    """
    Issue a real receipt for text using issue_receipt().
    Returns (receipt_cbor_path, input_bundle_path).
    """
    sys.path.insert(0, str(RCVA_ROOT))
    from core.receipt.issue import issue_receipt
    from core.receipt.schema import GENESIS_PREV_HASH
    from core.receipt.signer import SoftwareSigner
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

    signer = SoftwareSigner(Ed25519PrivateKey.generate())
    _, encoded = issue_receipt(text, MODEL, signer, GENESIS_PREV_HASH)

    receipt_path = tmp / "receipt.cbor"
    input_path   = tmp / "input.txt"
    receipt_path.write_bytes(encoded)
    input_path.write_bytes(text.encode("utf-8"))
    return receipt_path, input_path


# ── Happy path ────────────────────────────────────────────────────────────────

class TestReplayOk:

    def test_fresh_receipt_returns_ok(self, tmp_path):
        receipt_path, input_path = _issue_receipt(SAMPLE_TEXT, tmp_path)
        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result = json.loads(stdout)
        assert rc == 0, f"expected exit 0, got {rc}; stdout={stdout}"
        assert result["result"] == "ok"

    def test_ok_output_has_no_extra_fields(self, tmp_path):
        receipt_path, input_path = _issue_receipt(SAMPLE_TEXT, tmp_path)
        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result = json.loads(stdout)
        assert set(result.keys()) == {"result"}


# ── Mismatch paths ────────────────────────────────────────────────────────────

class TestReplayMismatch:

    def test_tampered_input_returns_input_hash_mismatch(self, tmp_path):
        receipt_path, input_path = _issue_receipt(SAMPLE_TEXT, tmp_path)
        # Overwrite the input file with different content
        (tmp_path / "input.txt").write_text("This is NOT the original input.", encoding="utf-8")
        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result = json.loads(stdout)
        assert rc == 1, f"expected exit 1, got {rc}"
        assert result["result"] == "mismatch"
        assert result["reason"] == "input_hash"

    def test_tampered_model_returns_model_hash_mismatch(self, tmp_path):
        receipt_path, input_path = _issue_receipt(SAMPLE_TEXT, tmp_path)
        # Write a different model file
        fake_model = tmp_path / "fake_model.py"
        fake_model.write_text("def detect(text): raise RuntimeError('tampered')\n")
        stdout, rc = _run_replay(receipt_path, input_path, fake_model)
        result = json.loads(stdout)
        assert rc == 1, f"expected exit 1, got {rc}"
        assert result["result"] == "mismatch"
        assert result["reason"] == "model_hash"

    def test_tampered_output_hash_in_receipt_returns_output_hash_mismatch(self, tmp_path):
        """Receipt with a wrong output_hash is detected at replay without re-running inference."""
        sys.path.insert(0, str(RCVA_ROOT))
        from core.receipt.schema import (
            GENESIS_PREV_HASH, build_receipt, encode_receipt, sha3_256
        )
        from core.receipt.issue import issue_receipt
        from core.receipt.signer import SoftwareSigner
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

        signer = SoftwareSigner(Ed25519PrivateKey.generate())
        receipt, _ = issue_receipt(SAMPLE_TEXT, MODEL, signer, GENESIS_PREV_HASH)

        # Tamper: replace output_hash with zeros, re-sign
        from core.receipt.schema import canonical_body_bytes
        receipt["output_hash"] = bytes(32)
        body = canonical_body_bytes(receipt)
        receipt["signature"] = signer.sign(body)
        encoded = encode_receipt(receipt)

        receipt_path = tmp_path / "receipt_tampered.cbor"
        receipt_path.write_bytes(encoded)
        input_path = tmp_path / "input.txt"
        input_path.write_bytes(SAMPLE_TEXT.encode("utf-8"))

        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result = json.loads(stdout)
        assert rc == 1
        assert result["result"] == "mismatch"
        assert result["reason"] == "output_hash"


# ── Refusal path ──────────────────────────────────────────────────────────────

class TestReplayRefused:

    def test_wrong_runtime_hash_refused_before_inference(self, tmp_path):
        """
        Critical acceptance criterion: replay must REFUSE (exit 2) when the receipt's
        runtime_hash does not match the current runtime.  It must not attempt inference.
        """
        sys.path.insert(0, str(RCVA_ROOT))
        from core.receipt.schema import (
            GENESIS_PREV_HASH, build_receipt, encode_receipt, sha3_256
        )
        from core.receipt.issue import _runtime_hash, _output_hash
        from core.receipt.signer import SoftwareSigner
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        import importlib.util

        signer = SoftwareSigner(Ed25519PrivateKey.generate())

        # Compute real hashes
        input_bytes   = SAMPLE_TEXT.encode("utf-8")
        input_hash    = sha3_256(input_bytes)
        model_hash    = sha3_256(MODEL.read_bytes())
        wrong_runtime = bytes([0xDE] * 32)  # deliberately wrong

        spec = importlib.util.spec_from_file_location("prism_tmp", MODEL)
        mod  = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        result = mod.detect(SAMPLE_TEXT)

        import json as _json
        output_canonical = _json.dumps({
            "cape_score": result.cape_score, "eacd_score": result.eacd_score,
            "ensemble_score": result.ensemble_score, "mpcv_score": result.mpcv_score,
        }, sort_keys=True, separators=(",", ":")).encode("utf-8")
        output_hash = sha3_256(output_canonical)

        receipt = build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=input_hash,
            model_hash=model_hash,
            runtime_hash=wrong_runtime,   # ← wrong; does not match requirements.txt hash
            output_hash=output_hash,
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
        )

        receipt_path = tmp_path / "receipt_wrong_runtime.cbor"
        receipt_path.write_bytes(encode_receipt(receipt))
        input_path = tmp_path / "input.txt"
        input_path.write_bytes(input_bytes)

        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result_obj = json.loads(stdout)

        assert rc == 2, (
            f"expected exit 2 (refused), got {rc}. "
            f"If rc==1 the harness ran inference despite wrong runtime — FAIL."
        )
        assert result_obj["result"] == "refused"
        assert result_obj["reason"] == "runtime_mismatch"

    def test_refused_exit_code_is_2_not_1(self, tmp_path):
        """Exit codes 1 (mismatch) and 2 (refused) must be distinguishable."""
        sys.path.insert(0, str(RCVA_ROOT))
        from core.receipt.schema import build_receipt, encode_receipt, GENESIS_PREV_HASH
        from core.receipt.signer import SoftwareSigner
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

        signer = SoftwareSigner(Ed25519PrivateKey.generate())
        receipt = build_receipt(
            prev_hash=GENESIS_PREV_HASH,
            input_hash=bytes(32),
            model_hash=bytes(32),
            runtime_hash=bytes(32),   # wrong
            output_hash=bytes(32),
            signer_id=signer.signer_id,
            sign_fn=signer.sign,
        )
        receipt_path = tmp_path / "receipt.cbor"
        receipt_path.write_bytes(encode_receipt(receipt))
        input_path = tmp_path / "input.txt"
        input_path.write_bytes(b"hello")

        _, rc = _run_replay(receipt_path, input_path, MODEL)
        assert rc == 2


# ── Error paths ───────────────────────────────────────────────────────────────

class TestReplayError:

    def test_corrupt_receipt_cbor_returns_error(self, tmp_path):
        receipt_path = tmp_path / "bad.cbor"
        receipt_path.write_bytes(b"\xff\xfe\xfd\x00\x01\x02corrupt")
        input_path = tmp_path / "input.txt"
        input_path.write_bytes(b"hello")
        stdout, rc = _run_replay(receipt_path, input_path, MODEL)
        result = json.loads(stdout)
        assert rc == 3
        assert result["result"] == "error"

    def test_missing_receipt_file_returns_error(self, tmp_path):
        input_path = tmp_path / "input.txt"
        input_path.write_bytes(b"hello")
        stdout, rc = _run_replay(
            tmp_path / "nonexistent.cbor", input_path, MODEL
        )
        result = json.loads(stdout)
        assert rc == 3
        assert result["result"] == "error"

    def test_wrong_argument_count_exits_3(self):
        proc = subprocess.run(
            [sys.executable, str(REPLAY), "only_one_arg"],
            capture_output=True, text=True, cwd=str(RCVA_ROOT),
        )
        assert proc.returncode == 3

    def test_non_utf8_input_caught_as_input_hash_mismatch(self, tmp_path):
        """
        Non-UTF-8 input bytes cannot hash-match the original UTF-8 text (preimage
        resistance), so the receipt's input_hash check fires first — exit 1 with
        reason 'input_hash', not exit 3.  The UTF-8 decode guard in replay is
        defense-in-depth; this test confirms the hash check already stops it.
        """
        receipt_path, _ = _issue_receipt(SAMPLE_TEXT, tmp_path)

        bad_input = tmp_path / "bad_input.bin"
        bad_input.write_bytes(b"\xff\xfe invalid utf-8 \x80\x81")

        stdout, rc = _run_replay(receipt_path, bad_input, MODEL)
        result = json.loads(stdout)
        # The hash check fires before UTF-8 decode — must be mismatch, not error
        assert rc == 1
        assert result["result"] == "mismatch"
        assert result["reason"] == "input_hash"
