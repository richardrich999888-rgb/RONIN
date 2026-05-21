"""PRISM service configuration via environment variables.

MODEL ACCURACY NOTICE — REQUIRED READING BEFORE STQC SUBMISSION
================================================================
The default vision backend is EfficientNet-B4 pretrained on ImageNet.
ImageNet pretraining gives a general-purpose feature extractor; it does NOT
confer deepfake-detection capability.  Classification results from this
backend must NOT be cited as deepfake-detection accuracy in any regulatory,
investor, or compliance submission.

To enable genuine deepfake detection accuracy (≥90% on FaceForensics++):
  1. Obtain a FaceForensics++-trained checkpoint (e.g. from the FF++ authors
     or a fine-tuned checkpoint trained on FF++ / DFDC / Celeb-DF).
  2. Set PRISM_CHECKPOINT_URL to a reachable HTTPS URL for that .pth file.
     The service will download and load it at startup automatically.
  3. Only after loading a deepfake-specific checkpoint may STQC deepfake
     accuracy figures be reported.

The text detection pipeline (CAPE / EACD / MPCV + ONNX TF-IDF classifier)
is independent of the vision backend and its accuracy metrics stand as
reported in reports/prism_accuracy_report.md.
"""

import os
import pathlib

# Directory of this file: services/prism/app/
_APP_DIR = pathlib.Path(__file__).parent
# Default ONNX path: services/prism/models/fallback.onnx
# Works natively (relative to source tree) and in Docker (override via env var).
_DEFAULT_ONNX_PATH = str(_APP_DIR.parent / "models" / "fallback.onnx")


class Config:
    # Network
    PORT: int = int(os.getenv("PRISM_PORT", "8085"))

    # Model: download from URL or use local ONNX fallback
    CHECKPOINT_URL: str = os.getenv("PRISM_CHECKPOINT_URL", "")
    # In Docker the Dockerfile sets PRISM_ONNX_FALLBACK_PATH=/models/fallback.onnx.
    # Natively (no Docker), defaults to <repo>/services/prism/models/fallback.onnx.
    ONNX_FALLBACK_PATH: str = os.getenv("PRISM_ONNX_FALLBACK_PATH", _DEFAULT_ONNX_PATH)

    # Inference
    IMAGE_SIZE: int = 380          # EfficientNet-B4 native input size
    BATCH_SIZE: int = 16           # max frames per forward pass (video)
    DEVICE: str = os.getenv("PRISM_DEVICE", "cpu")  # "cpu" or "cuda"

    # Determinism seed (must not be changed — part of startup assertion)
    SEED: int = 42

    # Thresholds used in unit-test assertions (not enforced at runtime)
    REAL_THRESHOLD: float = 0.30   # score < this → real
    FAKE_THRESHOLD: float = 0.70   # score > this → fake

    # HMAC signing shared secret (matches other services)
    SHARED_SECRET: str = os.getenv("KAIRON_SHARED_SECRET", "dev-secret-change-in-prod")


cfg = Config()
