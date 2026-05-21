"""
Issue a receipt for a PRISM heuristic inference run.

Used by the replay harness tests and the demo script.
"""

import hashlib
import importlib.util
import json
from pathlib import Path

from .schema import build_receipt, encode_receipt, sha3_256
from .signer import SoftwareSigner


def _runtime_hash() -> bytes:
    ref = Path(__file__).parent.parent.parent / "runtime" / "reference" / "requirements.txt"
    return sha3_256(ref.read_bytes())


def _output_hash(result) -> bytes:
    canonical = json.dumps(
        {
            "cape_score":     result.cape_score,
            "eacd_score":     result.eacd_score,
            "ensemble_score": result.ensemble_score,
            "mpcv_score":     result.mpcv_score,
        },
        sort_keys=True,
        separators=(",", ":"),
    ).encode("utf-8")
    return sha3_256(canonical)


def issue_receipt(
    text: str,
    model_path: Path,
    signer: SoftwareSigner,
    prev_hash: bytes,
) -> tuple[dict, bytes]:
    """
    Run PRISM heuristic inference on text, issue a receipt, return (receipt, encoded).
    """
    input_bytes = text.encode("utf-8")
    input_hash = sha3_256(input_bytes)
    model_hash = sha3_256(model_path.read_bytes())
    runtime_hash = _runtime_hash()

    spec = importlib.util.spec_from_file_location("prism_workload", model_path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    result = mod.detect(text)

    output_hash = _output_hash(result)

    receipt = build_receipt(
        prev_hash=prev_hash,
        input_hash=input_hash,
        model_hash=model_hash,
        runtime_hash=runtime_hash,
        output_hash=output_hash,
        signer_id=signer.signer_id,
        sign_fn=signer.sign,
    )
    return receipt, encode_receipt(receipt)
