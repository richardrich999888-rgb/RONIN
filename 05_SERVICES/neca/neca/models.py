"""NECA request / response types."""

from pydantic import BaseModel
from typing import Optional


class NecaRequest(BaseModel):
    request_id: str
    content_type: str
    content_hash: str
    raw_text: Optional[str] = None


class NecaSignals(BaseModel):
    """Per-signal breakdown returned alongside the fused score."""
    token_entropy: float
    free_energy: float
    entropy_production: float
    # Phase 17: structurally independent signals
    burstiness_index: float = 0.0
    perplexity_variance: float = 0.0


class NecaResponse(BaseModel):
    request_id: str
    # Primary NECA output: 0.0 = human-like, 1.0 = AI-like.
    neca_ai_score: float
    neca_human_score: float
    content_type_supported: bool
    signals: Optional[NecaSignals] = None
    evaluated_at: str
    processing_ms: int
    # Phase 17: expose raw new signals at top level for CCVL/EEE
    burstiness_index: float = 0.0
    perplexity_variance: float = 0.0
