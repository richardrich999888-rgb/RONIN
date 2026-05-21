"""
KAIRON PRISM — Phase 12 ML Text Detector (V2)

Loads the Phase 12 calibrated model:
  - models/calibrated_model.onnx      (LR on 164-dim feature vector)
  - models/feature_extractor.pkl      (TF-IDF SVD + 14 engineered features)
  - models/isotonic_calibrator.pkl    (isotonic calibration layer)
  - results/final_threshold.json      (optimal decision threshold)

Exposes:
    ml_score(text: str) -> float   # calibrated P(AI-generated) in [0, 1]

Falls back gracefully to None if model files are absent (heuristics take over).
"""
from __future__ import annotations

import json
import logging
import pickle
import sys
from pathlib import Path

# Ensure the app/ directory is in sys.path so that pickle can resolve
# FeatureExtractor (serialised as module 'features', which lives in app/).
_APP_DIR = str(Path(__file__).parent)
if _APP_DIR not in sys.path:
    sys.path.insert(0, _APP_DIR)

logger = logging.getLogger(__name__)

_MODELS_DIR  = Path(__file__).parent.parent / "models"
_RESULTS_DIR = Path(__file__).parent.parent / "results"

_ONNX_V2     = _MODELS_DIR / "calibrated_model.onnx"
_EXTRACTOR   = _MODELS_DIR / "feature_extractor.pkl"
_CALIBRATOR  = _MODELS_DIR / "isotonic_calibrator.pkl"
_THRESHOLD   = _RESULTS_DIR / "final_threshold.json"

# Legacy v1 path (50-sample TF-IDF + LR — kept as fallback)
_ONNX_V1     = _MODELS_DIR / "text_classifier.onnx"

_session         = None   # onnxruntime.InferenceSession
_inp_name        = None   # str
_extractor       = None   # FeatureExtractor instance
_calibrator      = None   # IsotonicRegression instance
_threshold: float = 0.5   # decision threshold


def _load() -> bool:
    """Load v2 model stack once. Falls back to v1 if v2 artefacts absent."""
    global _session, _inp_name, _extractor, _calibrator, _threshold

    if _session is not None:
        return True

    try:
        import numpy as np  # noqa: F401
        import onnxruntime as ort

        # ── V2 path ──────────────────────────────────────────────────────────
        if _ONNX_V2.exists() and _EXTRACTOR.exists():
            with open(_EXTRACTOR, "rb") as fh:
                _extractor = pickle.load(fh)

            if _CALIBRATOR.exists():
                with open(_CALIBRATOR, "rb") as fh:
                    _calibrator = pickle.load(fh)

            if _THRESHOLD.exists():
                data = json.loads(_THRESHOLD.read_text())
                _threshold = float(data.get("optimal_threshold", 0.5))

            _session  = ort.InferenceSession(
                str(_ONNX_V2), providers=["CPUExecutionProvider"]
            )
            _inp_name = _session.get_inputs()[0].name
            logger.info(
                "PRISM v2 model loaded: %s  threshold=%.4f",
                _ONNX_V2.name, _threshold,
            )
            return True

        # ── V1 fallback ───────────────────────────────────────────────────────
        if _ONNX_V1.exists():
            _session  = ort.InferenceSession(
                str(_ONNX_V1), providers=["CPUExecutionProvider"]
            )
            _inp_name = _session.get_inputs()[0].name
            logger.info("PRISM v1 model loaded (v2 artefacts not found): %s", _ONNX_V1.name)
            return True

        logger.info("No ML model found — heuristics only")
        return False

    except Exception as exc:
        logger.warning("Could not load ML model: %s", exc)
        _session = None
        return False


def is_loaded() -> bool:
    return _session is not None


def ml_score(text: str) -> float | None:
    """
    Return calibrated P(AI-generated) in [0, 1].
    Returns None if no model is loaded (heuristics will be used instead).
    """
    if _session is None:
        if not _load():
            return None

    try:
        import numpy as np

        # ── V2 inference: feature extraction → ONNX → isotonic calibration ──
        if _extractor is not None:
            features = _extractor.transform([text])          # (1, 164) float32
            outputs  = _session.run(None, {_inp_name: features})
            # outputs[1] = probabilities array shape (1, 2): [p_human, p_ai]
            raw_prob = float(outputs[1][0][1])

            if _calibrator is not None:
                cal_prob = float(_calibrator.transform(np.array([raw_prob]))[0])
                return cal_prob

            return raw_prob

        # ── V1 fallback inference: raw text → ONNX ───────────────────────────
        inp     = np.array([[text]])
        outputs = _session.run(None, {_inp_name: inp})
        probs   = outputs[1]
        return float(probs[0][1])

    except Exception as exc:
        logger.warning("ML inference failed: %s", exc)
        return None


def optimal_threshold() -> float:
    """Return the decision threshold from threshold optimisation (default 0.5)."""
    return _threshold


# Attempt load at import time (non-fatal)
_load()
