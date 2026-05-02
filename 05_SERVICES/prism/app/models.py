"""PRISM request/response models."""
from pydantic import BaseModel, Field
from typing import Literal, Optional


class DetectRequest(BaseModel):
    content: str = Field(..., description="Plain text or base64-encoded content to analyse")
    content_type: Literal["text", "image_base64"] = Field(
        default="text",
        description="Content type. Only 'text' is fully supported in Phase 1.",
    )
    trace_id: str = Field(..., description="Pipeline trace identifier from the gateway")


class DetectResponse(BaseModel):
    trace_id: str
    # Individual detector scores — 0.0 = likely human, 1.0 = likely AI
    cape_score: float = Field(..., ge=0.0, le=1.0, description="Content Authenticity Pattern Examination")
    eacd_score: float = Field(..., ge=0.0, le=1.0, description="Entropy-based AI Content Detection (primary)")
    mpcv_score: float = Field(..., ge=0.0, le=1.0, description="Multi-Pass Coherence Verification")
    ensemble_score: float = Field(..., ge=0.0, le=1.0, description="Weighted ensemble of all detectors")
    content_hash: str = Field(..., description="SHA-256 hex digest of the raw content bytes")
    processing_ms: int = Field(..., ge=0, description="Wall-clock detection time in milliseconds")
    # Metadata for explainability
    word_count: int
    char_count: int
    insufficient_data: bool = Field(
        default=False,
        description="True when content is too short for reliable detection (< 50 words). "
                    "Scores revert to 0.5 (uncertain) in this case.",
    )


class HealthResponse(BaseModel):
    status: str = "ok"
    service: str = "prism"
    version: str = "0.1.0"
    # Honest capability declaration
    detection_methods: list[str] = ["CAPE", "EACD", "MPCV"]
    accuracy_note: str = (
        "Statistical detector. Expected accuracy ~65-72% on balanced AI/human corpora. "
        "Replace with fine-tuned transformer for >90% accuracy in production."
    )
