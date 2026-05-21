"""Structured JSON logging for PRISM inference requests."""

import json
import sys
import time
from typing import Any


def _emit(record: dict[str, Any]) -> None:
    """Write a single JSON line to stdout."""
    print(json.dumps(record, ensure_ascii=False), flush=True)


def log_inference(
    *,
    trace_id: str,
    content_type: str,
    file_name: str,
    file_size_bytes: int,
    model_backend: str,           # "torch" | "onnx"
    prism_score: float,
    frame_count: int | None,
    processing_ms: int,
    status: str = "ok",
    error: str | None = None,
) -> None:
    """Emit one structured JSON log line per inference request."""
    _emit({
        "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "service": "prism",
        "event": "inference",
        "trace_id": trace_id,
        "content_type": content_type,
        "file_name": file_name,
        "file_size_bytes": file_size_bytes,
        "model_backend": model_backend,
        "prism_score": round(prism_score, 4) if prism_score is not None else None,
        "frame_count": frame_count,
        "processing_ms": processing_ms,
        "status": status,
        "error": error,
    })


def log_startup(*, model_backend: str, model_path: str, determinism_ok: bool) -> None:
    """Emit startup log after model load and determinism assertion."""
    _emit({
        "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "service": "prism",
        "event": "startup",
        "model_backend": model_backend,
        "model_path": model_path,
        "determinism_ok": determinism_ok,
    })


def log_error(*, event: str, error: str, **kwargs: Any) -> None:
    _emit({
        "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "service": "prism",
        "event": event,
        "status": "error",
        "error": error,
        **kwargs,
    })
