"""
kairon-prism — AI content detection service (image, video, text)

Endpoints:
  GET  /health           — liveness probe
  POST /v1/detect        — multipart file upload → deepfake / AI content score
  GET  /v1/model/info    — model backend metadata
"""

import hashlib
import io
import time
import uuid
from contextlib import asynccontextmanager

from fastapi import FastAPI, File, Form, HTTPException, UploadFile
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

from . import model as _model
from .config import cfg
from .logging_utils import log_error, log_inference

# ── Lifespan: load model once at startup ──────────────────────────────────────


@asynccontextmanager
async def lifespan(app: FastAPI):
    _model.load()
    yield


# ── App ───────────────────────────────────────────────────────────────────────

app = FastAPI(
    title="KAIRON PRISM",
    description=(
        "AI content detection: deepfake image/video scoring and "
        "statistical text AI-detection (CAPE + EACD + MPCV)."
    ),
    version="0.2.0",
    docs_url=None,
    redoc_url=None,
    lifespan=lifespan,
)

# ── Response models ───────────────────────────────────────────────────────────


class HealthResponse(BaseModel):
    status: str = "ok"
    service: str = "prism"
    version: str = "0.2.0"
    model_loaded: bool
    backend: str


class SignalBreakdown(BaseModel):
    """Four deterministic risk signals for CCVL fusion (text content only)."""
    entropy_score: float = Field(..., ge=0.0, le=1.0,
        description="Shannon entropy over word tokens, normalised 0–1. Higher = more human-like.")
    sentence_variance: float = Field(..., ge=0.0, le=1.0,
        description="Normalised std-dev of sentence lengths. Higher = more irregular = human-like.")
    repetition_score: float = Field(..., ge=0.0, le=1.0,
        description="5-gram repetition rate. Higher = more AI-like.")
    structure_score: float = Field(..., ge=0.0, le=1.0,
        description="Mean of punctuation density and paragraph uniformity. Higher = more AI-like.")


class DetectResponse(BaseModel):
    request_id: str
    trace_id: str
    content_type: str                    # "image" | "video" | "text"
    prism_score: float = Field(..., ge=0.0, le=1.0)
    # Vision fields (image/video only)
    frame_count: int | None = None
    max_frame_score: float | None = None
    # Text fields (text only)
    cape_score: float | None = None
    eacd_score: float | None = None
    mpcv_score: float | None = None
    ensemble_score: float | None = None  # alias for prism_score when text
    # Risk signals (text only) — used by CCVL fusion engine
    signals: SignalBreakdown | None = None
    # Shared metadata
    content_hash: str
    processing_ms: int
    insufficient_data: bool = False
    model_backend: str
    # Phase 17: Genre classification for FPR calibration
    genre: str = "narrative"              # detected text genre
    genre_calibration: float = 0.0        # calibration offset applied
    raw_score: float = 0.0                # pre-calibration score


class ModelInfoResponse(BaseModel):
    service: str = "prism"
    version: str = "0.2.0"
    backend: str
    model_path: str
    image_size: int
    device: str
    text_detectors: list[str] = ["CAPE", "EACD", "MPCV"]
    text_ensemble_weights: dict[str, float] = {"EACD": 0.50, "CAPE": 0.25, "MPCV": 0.25}
    accuracy_note: str = (
        "Vision: EfficientNet-B4 (FaceForensics++ checkpoint if available, else ImageNet pretrained). "
        "Text: statistical detectors, expected accuracy 65-72% without fine-tuning."
    )


# ── Helper: detect content kind from MIME type ────────────────────────────────

_IMAGE_TYPES = {"image/jpeg", "image/png", "image/webp", "image/gif", "image/bmp"}
_VIDEO_TYPES = {"video/mp4", "video/mpeg", "video/quicktime", "video/x-msvideo", "video/webm"}
_TEXT_TYPES  = {"text/plain", "application/json"}


def _classify_file(content_type: str | None, filename: str) -> str:
    """Return 'image', 'video', or 'text'."""
    ct = (content_type or "").lower().split(";")[0].strip()
    if ct in _IMAGE_TYPES:
        return "image"
    if ct in _VIDEO_TYPES:
        return "video"
    if ct in _TEXT_TYPES:
        return "text"

    # Fall back to extension
    ext = (filename or "").lower().rsplit(".", 1)[-1]
    if ext in {"jpg", "jpeg", "png", "webp", "bmp", "gif"}:
        return "image"
    if ext in {"mp4", "avi", "mov", "mkv", "webm", "mpg", "mpeg"}:
        return "video"
    return "text"


# ── Phase 17: Genre classification for FPR calibration ─────────────────────────

import re

# Genre-specific calibration offsets.
# These shift the PRISM raw score DOWN for genres that naturally resemble AI text,
# reducing false positives.
_GENRE_CALIBRATION = {
    "conversational": 0.00,
    "narrative":      0.00,
    "technical":     -0.05,
    "formal_qa":     -0.12,   # Dolly fix: strongest offset
    "academic":      -0.08,
}


def classify_genre(text: str) -> str:
    """
    Classify text into one of 5 genres using structural heuristics.
    No ML model — pure rule-based for speed (<1ms) and determinism.

    Returns: 'conversational', 'narrative', 'technical', 'formal_qa', 'academic'
    """
    text_lower = text.lower().strip()
    lines = text.strip().split("\n")
    sentences = re.split(r"[.!?]+", text)
    sentences = [s.strip() for s in sentences if s.strip()]

    # Feature extraction
    has_question_mark = "?" in text
    question_ratio = text.count("?") / max(len(sentences), 1)
    avg_sentence_length = (
        sum(len(s.split()) for s in sentences) / max(len(sentences), 1)
    )
    has_numbered_list = bool(re.search(r"^\s*\d+[.)]\s", text, re.MULTILINE))
    has_bullet_list = bool(re.search(r"^\s*[-*\u2022]\s", text, re.MULTILINE))
    has_code_block = "```" in text or bool(
        re.search(r"^\s{4,}\S", text, re.MULTILINE)
    )
    has_citations = bool(re.search(r"\(\d{4}\)|\[\d+\]", text))

    # Short informal text → conversational
    if len(text) < 200 and avg_sentence_length < 15:
        return "conversational"

    # Code or technical markers → technical
    if has_code_block or text.count("()") > 2 or text.count("{}") > 1:
        return "technical"

    # Academic markers (citations, abstract-like structure)
    if has_citations or text_lower.startswith("abstract"):
        return "academic"

    # Q&A format detection (the Dolly pattern)
    # High question ratio + structured answers + formal tone
    if question_ratio > 0.15 and (has_numbered_list or has_bullet_list):
        return "formal_qa"
    if has_question_mark and avg_sentence_length > 18 and len(lines) > 3:
        # Long formal text with questions = likely instructional Q&A
        return "formal_qa"

    # Default: narrative
    return "narrative"


def calibrated_score(raw_score: float, genre: str) -> float:
    """Apply genre-specific calibration. Deterministic, pure function."""
    offset = _GENRE_CALIBRATION.get(genre, 0.0)
    return max(0.0, min(1.0, raw_score + offset))


# ── Endpoints ─────────────────────────────────────────────────────────────────


@app.get("/health", response_model=HealthResponse)
async def health() -> HealthResponse:
    info = _model.backend_info()
    return HealthResponse(
        model_loaded=_model.is_loaded(),
        backend=info["backend"],
    )


@app.post("/v1/detect", response_model=DetectResponse)
async def detect(
    file: UploadFile = File(..., description="Image, video, or plain-text file to analyse"),
    trace_id: str = Form(default_factory=lambda: str(uuid.uuid4())),
) -> DetectResponse:
    """
    Analyse an uploaded file for AI-generated / deepfake content.

    - Images (jpg, png, webp): EfficientNet-B4 forward pass.
    - Videos (mp4, avi, mov): 1fps frame extraction → per-frame inference → mean score.
    - Text (txt): statistical CAPE + EACD + MPCV ensemble.

    Returns a `prism_score` in [0, 1] where 0 = likely real/human, 1 = likely AI/fake.
    """
    request_id = str(uuid.uuid4())
    t0 = time.monotonic()

    raw_bytes = await file.read()
    file_size = len(raw_bytes)
    content_hash = hashlib.sha256(raw_bytes).hexdigest()
    kind = _classify_file(file.content_type, file.filename or "")

    try:
        if kind == "image":
            prism_score, frame_count, max_score, extra = await _handle_image(raw_bytes)

        elif kind == "video":
            prism_score, frame_count, max_score, extra = await _handle_video(raw_bytes)

        else:  # text
            prism_score, frame_count, max_score, extra = _handle_text(
                raw_bytes, content_hash
            )

    except Exception as exc:
        processing_ms = int((time.monotonic() - t0) * 1000)
        log_inference(
            trace_id=trace_id,
            content_type=kind,
            file_name=file.filename or "",
            file_size_bytes=file_size,
            model_backend=_model.backend_info()["backend"],
            prism_score=0.5,
            frame_count=None,
            processing_ms=processing_ms,
            status="error",
            error=str(exc),
        )
        raise HTTPException(status_code=422, detail=str(exc)) from exc

    processing_ms = int((time.monotonic() - t0) * 1000)
    backend = _model.backend_info()["backend"]

    log_inference(
        trace_id=trace_id,
        content_type=kind,
        file_name=file.filename or "",
        file_size_bytes=file_size,
        model_backend=backend,
        prism_score=prism_score,
        frame_count=frame_count,
        processing_ms=processing_ms,
    )

    return DetectResponse(
        request_id=request_id,
        trace_id=trace_id,
        content_type=kind,
        prism_score=round(prism_score, 4),
        frame_count=frame_count,
        max_frame_score=round(max_score, 4) if max_score is not None else None,
        content_hash=content_hash,
        processing_ms=processing_ms,
        model_backend=backend,
        **extra,
    )


@app.get("/v1/model/info", response_model=ModelInfoResponse)
async def model_info() -> ModelInfoResponse:
    info = _model.backend_info()
    return ModelInfoResponse(
        backend=info["backend"],
        model_path=info["model_path"],
        image_size=info["image_size"],
        device=info["device"],
    )


# ── Internal handlers ─────────────────────────────────────────────────────────


async def _handle_image(raw: bytes):
    """Score a single image. Returns (mean_score, frame_count, max_score, extra)."""
    if not _model.is_loaded():
        # Return neutral score when vision model is not loaded (no-model fallback)
        return 0.5, 1, 0.5, {"model_fallback": True}

    try:
        from PIL import Image
    except ImportError:
        raise RuntimeError("Pillow is not installed")

    img = Image.open(io.BytesIO(raw)).convert("RGB")
    scores = _model.score_images([img])
    s = scores[0]
    return s, 1, s, {}


async def _handle_video(raw: bytes):
    """Extract 1fps frames, score each, return (mean, count, max, extra)."""
    if not _model.is_loaded():
        # Return neutral score when vision model is not loaded (no-model fallback)
        return 0.5, 0, 0.5, {"model_fallback": True}

    from .video import VideoExtractionError, extract_frames_at_1fps

    frames = extract_frames_at_1fps(raw)
    scores = _model.score_images(frames)
    mean_score = sum(scores) / len(scores)
    max_score = max(scores)
    return mean_score, len(frames), max_score, {}


def _handle_text(raw: bytes, content_hash: str):
    """Run ML + CAPE/EACD/MPCV on text content. Returns (ensemble, None, None, extra)."""
    from .detector import detect as _detect, compute_signals
    from . import ml_detector as _ml

    try:
        text = raw.decode("utf-8", errors="replace")
    except Exception as exc:
        raise ValueError(f"Could not decode text: {exc}") from exc

    result = _detect(text)

    # Blend ML score (if available) with heuristic ensemble
    ml = _ml.ml_score(text)
    if ml is not None:
        # 60% ML, 40% heuristics
        raw_final = round(0.60 * ml + 0.40 * result.ensemble_score, 4)
        ml_backend = "onnx"
    else:
        raw_final = result.ensemble_score
        ml_backend = "heuristic"

    # Phase 17: Genre classification + calibration
    genre = classify_genre(text)
    genre_offset = _GENRE_CALIBRATION.get(genre, 0.0)
    final_score = calibrated_score(raw_final, genre)

    # Compute risk signals for CCVL fusion
    raw_signals = compute_signals(text)
    signals = SignalBreakdown(**raw_signals)

    extra = {
        "cape_score": result.cape_score,
        "eacd_score": result.eacd_score,
        "mpcv_score": result.mpcv_score,
        "ensemble_score": final_score,
        "insufficient_data": result.insufficient_data,
        "signals": signals,
        "genre": genre,
        "genre_calibration": genre_offset,
        "raw_score": raw_final,
    }
    return final_score, None, None, extra
