"""
PRISM Vision Model — EfficientNet-B4 deepfake detector.

Load order:
  1. Try to download a fine-tuned checkpoint from PRISM_CHECKPOINT_URL.
  2. If unavailable / empty, try to load from PRISM_ONNX_FALLBACK_PATH.
  3. If ONNX file not found, generate it on the fly from timm ImageNet
     pretrained weights (requires timm to be installed).

All inference is deterministic: torch.manual_seed(42) is set once at import
time and never changed.  A startup assertion verifies that two forward passes
on the same synthetic input produce identical float scores.
"""

from __future__ import annotations

import hashlib
import io
import logging
import math
import os
import random
from typing import Sequence

import numpy as np

from .config import cfg
from .logging_utils import log_error, log_startup

logger = logging.getLogger("prism.model")

# ── Determinism ───────────────────────────────────────────────────────────────

random.seed(cfg.SEED)
np.random.seed(cfg.SEED)
os.environ.setdefault("PYTHONHASHSEED", str(cfg.SEED))

_TORCH_AVAILABLE = False
_TIMM_AVAILABLE = False
_ONNX_AVAILABLE = False

try:
    import torch
    import torch.nn as nn
    torch.manual_seed(cfg.SEED)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(cfg.SEED)
        torch.backends.cudnn.deterministic = True
        torch.backends.cudnn.benchmark = False
    _TORCH_AVAILABLE = True
except ImportError:
    pass

try:
    import timm
    _TIMM_AVAILABLE = True
except ImportError:
    pass

try:
    import onnxruntime as ort
    _ONNX_AVAILABLE = True
except ImportError:
    pass

try:
    from PIL import Image
    _PIL_AVAILABLE = True
except ImportError:
    _PIL_AVAILABLE = False

# ── Constants ─────────────────────────────────────────────────────────────────

_IMAGE_SIZE = cfg.IMAGE_SIZE   # 380 for EfficientNet-B4
_IMAGENET_MEAN = (0.485, 0.456, 0.406)
_IMAGENET_STD  = (0.229, 0.224, 0.225)

# Fixed synthetic test image used for the startup determinism assertion.
# 3 × IMAGE_SIZE × IMAGE_SIZE uint8 zeros (black image), reproducible.
_DETERMINISM_SEED_VALUE = 42
_rng = np.random.RandomState(_DETERMINISM_SEED_VALUE)
_STARTUP_TEST_ARRAY: np.ndarray = _rng.randint(
    0, 256, (3, _IMAGE_SIZE, _IMAGE_SIZE), dtype=np.uint8
)


# ── Preprocessing ─────────────────────────────────────────────────────────────

def _preprocess_pil(img) -> np.ndarray:
    """
    Resize, centre-crop, normalise a PIL.Image to (1, 3, H, W) float32 ndarray.
    Same pipeline as torchvision transforms without importing torchvision.
    """
    # Resize shorter side to IMAGE_SIZE
    w, h = img.size
    scale = _IMAGE_SIZE / min(w, h)
    new_w = math.ceil(w * scale)
    new_h = math.ceil(h * scale)
    img = img.resize((new_w, new_h), resample=2)  # BILINEAR

    # Centre crop
    left = (new_w - _IMAGE_SIZE) // 2
    top  = (new_h - _IMAGE_SIZE) // 2
    img = img.crop((left, top, left + _IMAGE_SIZE, top + _IMAGE_SIZE))

    # → float32 CHW normalised
    arr = np.asarray(img, dtype=np.float32) / 255.0   # HWC [0,1]
    arr = (arr - np.array(_IMAGENET_MEAN)) / np.array(_IMAGENET_STD)
    arr = arr.transpose(2, 0, 1)                       # CHW
    return arr[np.newaxis, ...]                        # 1CHW


def _preprocess_array(chw_uint8: np.ndarray) -> np.ndarray:
    """Preprocess a (3, H, W) uint8 ndarray directly (used by startup assertion)."""
    arr = chw_uint8.astype(np.float32).transpose(1, 2, 0) / 255.0  # HWC
    arr = (arr - np.array(_IMAGENET_MEAN)) / np.array(_IMAGENET_STD)
    arr = arr.transpose(2, 0, 1)
    return arr[np.newaxis, ...]


# ── Model backends ────────────────────────────────────────────────────────────

class _TorchBackend:
    """Runs inference with a timm EfficientNet-B4 (PyTorch)."""

    def __init__(self, model, device: str):
        self._model = model
        self._device = device
        self._model.eval()

    def predict_batch(self, inputs: np.ndarray) -> np.ndarray:
        """
        inputs: (N, 3, H, W) float32
        returns: (N,) float32 scores in [0, 1]
        """
        with torch.no_grad():
            t = torch.from_numpy(inputs).to(self._device)
            logits = self._model(t)          # (N, 1) or (N, 2)
            if logits.shape[-1] == 1:
                scores = torch.sigmoid(logits).squeeze(-1)
            else:
                scores = torch.softmax(logits, dim=-1)[:, 1]
        return scores.cpu().numpy().astype(np.float32)

    @property
    def backend_name(self) -> str:
        return "torch"


class _OnnxBackend:
    """Runs inference with an ONNX model via onnxruntime."""

    def __init__(self, onnx_path: str):
        so = ort.SessionOptions()
        so.inter_op_num_threads = 4
        so.intra_op_num_threads = 4
        self._session = ort.InferenceSession(
            onnx_path,
            sess_options=so,
            providers=["CPUExecutionProvider"],
        )
        self._input_name = self._session.get_inputs()[0].name

    def predict_batch(self, inputs: np.ndarray) -> np.ndarray:
        outputs = self._session.run(None, {self._input_name: inputs})
        raw = outputs[0]  # (N, 1) or (N, 2)
        if raw.shape[-1] == 1:
            scores = 1.0 / (1.0 + np.exp(-raw.squeeze(-1)))  # sigmoid
        else:
            exp = np.exp(raw - raw.max(axis=-1, keepdims=True))
            scores = (exp / exp.sum(axis=-1, keepdims=True))[:, 1]
        return scores.astype(np.float32)

    @property
    def backend_name(self) -> str:
        return "onnx"


# ── Loading logic ──────────────────────────────────────────────────────────────

def _download_checkpoint(url: str) -> str | None:
    """Download checkpoint to a temp file and return the path, or None on error."""
    if not url:
        return None
    try:
        import tempfile
        import urllib.request
        tmp = tempfile.mktemp(suffix=".pth")
        logger.info("Downloading checkpoint from %s", url)
        urllib.request.urlretrieve(url, tmp)
        return tmp
    except Exception as exc:
        logger.warning("Checkpoint download failed: %s", exc)
        return None


def _load_torch_model(checkpoint_path: str | None):
    """Load timm EfficientNet-B4 and optionally load fine-tuned weights."""
    if not _TIMM_AVAILABLE:
        raise ImportError("timm is not installed")

    model = timm.create_model(
        "efficientnet_b4",
        pretrained=(checkpoint_path is None),
        num_classes=1,
    )

    if checkpoint_path and os.path.exists(checkpoint_path):
        state = torch.load(checkpoint_path, map_location="cpu")
        # Support checkpoints that wrap state_dict under a key
        if isinstance(state, dict) and "state_dict" in state:
            state = state["state_dict"]
        if isinstance(state, dict) and "model" in state:
            state = state["model"]
        model.load_state_dict(state, strict=False)
        logger.info("Loaded fine-tuned checkpoint: %s", checkpoint_path)
    else:
        logger.info("Using ImageNet pretrained EfficientNet-B4 (no fine-tuned checkpoint)")

    model = model.to(cfg.DEVICE)
    return _TorchBackend(model, cfg.DEVICE)


def _load_onnx_backend(path: str) -> _OnnxBackend:
    if not _ONNX_AVAILABLE:
        raise ImportError("onnxruntime is not installed")
    if not os.path.exists(path):
        raise FileNotFoundError(f"ONNX fallback not found: {path}")
    return _OnnxBackend(path)


def _generate_onnx_from_timm(output_path: str) -> _OnnxBackend:
    """
    Generate an ONNX model on the fly from timm ImageNet pretrained weights.
    Used when no checkpoint URL and no pre-built ONNX file are available.
    """
    if not _TIMM_AVAILABLE:
        raise ImportError("timm is not installed — cannot generate ONNX")
    if not _ONNX_AVAILABLE:
        raise ImportError("onnxruntime is not installed — cannot run ONNX")

    import onnx
    import torch.quantization

    model = timm.create_model("efficientnet_b4", pretrained=True, num_classes=1)
    model.eval()

    dummy = torch.zeros(1, 3, _IMAGE_SIZE, _IMAGE_SIZE)
    os.makedirs(os.path.dirname(output_path) or ".", exist_ok=True)

    torch.onnx.export(
        model,
        dummy,
        output_path,
        opset_version=17,
        input_names=["input"],
        output_names=["output"],
        dynamic_axes={"input": {0: "batch"}, "output": {0: "batch"}},
    )

    # INT8 dynamic quantisation — reduces size ~4×, minimal accuracy loss
    import onnx
    from onnxruntime.quantization import QuantType, quantize_dynamic
    quantised_path = output_path.replace(".onnx", "_q.onnx")
    quantize_dynamic(output_path, quantised_path, weight_type=QuantType.QInt8)
    os.replace(quantised_path, output_path)

    logger.info("Generated quantised ONNX fallback at %s", output_path)
    return _OnnxBackend(output_path)


# ── Startup assertion ─────────────────────────────────────────────────────────

def _assert_deterministic(backend) -> bool:
    """
    Run inference twice on the fixed synthetic array.
    Assert the scores are identical (bit-exact).
    Logs and returns False (does not raise) so the service can still start
    with a warning rather than crashing in a container restart loop.
    """
    arr = _preprocess_array(_STARTUP_TEST_ARRAY)
    s1 = float(backend.predict_batch(arr)[0])
    s2 = float(backend.predict_batch(arr)[0])
    ok = math.isclose(s1, s2, rel_tol=0.0, abs_tol=0.0)
    if not ok:
        log_error(
            event="determinism_assertion",
            error=f"Non-deterministic inference: {s1} != {s2}",
            backend=backend.backend_name,
        )
    return ok


# ── Module-level singleton (loaded once at startup) ────────────────────────────

_backend = None
_backend_name: str = "unloaded"
_model_path: str = "none"


def load() -> None:
    """
    Load the model. Called once from the FastAPI lifespan hook.
    Sets module-level _backend, _backend_name, _model_path.
    """
    global _backend, _backend_name, _model_path

    # Step 1: try torch + checkpoint
    if _TORCH_AVAILABLE and _TIMM_AVAILABLE:
        checkpoint_path = _download_checkpoint(cfg.CHECKPOINT_URL)
        try:
            _backend = _load_torch_model(checkpoint_path)
            _model_path = checkpoint_path or "timm:efficientnet_b4:pretrained"
            _backend_name = "torch"
        except Exception as exc:
            logger.warning("torch model load failed (%s), trying ONNX", exc)

    # Step 2: try pre-built ONNX
    if _backend is None and _ONNX_AVAILABLE:
        try:
            _backend = _load_onnx_backend(cfg.ONNX_FALLBACK_PATH)
            _model_path = cfg.ONNX_FALLBACK_PATH
            _backend_name = "onnx"
        except (FileNotFoundError, ImportError) as exc:
            logger.warning("ONNX load failed (%s), generating from timm", exc)

    # Step 3: generate ONNX on the fly
    if _backend is None and _TIMM_AVAILABLE and _ONNX_AVAILABLE:
        try:
            _backend = _generate_onnx_from_timm(cfg.ONNX_FALLBACK_PATH)
            _model_path = cfg.ONNX_FALLBACK_PATH
            _backend_name = "onnx"
        except Exception as exc:
            logger.error("ONNX generation failed: %s", exc)

    if _backend is None:
        logger.critical(
            "No model backend could be loaded. "
            "Install torch+timm or onnxruntime and provide an ONNX file."
        )
        det_ok = False
    else:
        det_ok = _assert_deterministic(_backend)

    log_startup(
        model_backend=_backend_name,
        model_path=_model_path,
        determinism_ok=det_ok,
    )


# ── Public inference API ───────────────────────────────────────────────────────

def score_images(pil_images: list) -> list[float]:
    """
    Run inference on a list of PIL.Image.Image objects.
    Returns a list of float scores in [0, 1] (0 = real, 1 = fake).
    Processes in batches of cfg.BATCH_SIZE.
    """
    if _backend is None:
        raise RuntimeError("Model not loaded. Call model.load() at startup.")

    if not _PIL_AVAILABLE:
        raise RuntimeError("Pillow is not installed")

    # Preprocess all images
    arrays = [_preprocess_pil(img.convert("RGB")) for img in pil_images]

    scores: list[float] = []
    for i in range(0, len(arrays), cfg.BATCH_SIZE):
        batch = np.concatenate(arrays[i : i + cfg.BATCH_SIZE], axis=0)
        batch_scores = _backend.predict_batch(batch)
        scores.extend(float(s) for s in batch_scores)

    return scores


def score_image_bytes(image_bytes: bytes) -> float:
    """Convenience wrapper: score a single image from raw bytes."""
    if not _PIL_AVAILABLE:
        raise RuntimeError("Pillow is not installed")
    from PIL import Image as _Image
    img = _Image.open(io.BytesIO(image_bytes))
    return score_images([img])[0]


def is_loaded() -> bool:
    return _backend is not None


def backend_info() -> dict:
    return {
        "backend": _backend_name,
        "model_path": _model_path,
        "image_size": _IMAGE_SIZE,
        "device": cfg.DEVICE,
    }
