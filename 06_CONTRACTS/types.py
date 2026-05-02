"""
kairon-contracts — canonical inter-service types (Python edition)
"""

from __future__ import annotations

from enum import Enum
from typing import List, Optional

from pydantic import BaseModel, Field


class ContentType(str, Enum):
    image = "image"
    video = "video"
    text = "text"
    audio = "audio"


class Verdict(str, Enum):
    Trusted = "Trusted"
    Suspect = "Suspect"
    Rejected = "Rejected"


class KtsTriStateVerdict(str, Enum):
    AI = "AI"
    HUMAN = "HUMAN"
    UNCERTAIN = "UNCERTAIN"


class TrustRequest(BaseModel):
    request_id: str
    content_hash: str = Field(..., pattern=r"^[0-9a-f]{64}$")
    content_type: ContentType
    agent_token: str = ""
    submitted_at: str


class ComponentScores(BaseModel):
    prism_score: float = Field(..., ge=0.0, le=1.0)
    aip_verified: bool
    ccvl_score: float = Field(..., ge=0.0, le=1.0)
    vcp_content_hash: str
    vcp_transaction_hash: str


class RiskSignals(BaseModel):
    entropy_score: float
    sentence_variance: float
    repetition_score: float
    structure_score: float


class EvidenceBlock(BaseModel):
    provenance: str
    entropy: str
    statistical: str
    consensus: str


class ScoreSignals(BaseModel):
    prism_score: float
    neca_score: Optional[float] = None
    provenance_score: Optional[float] = None


class ProofBlock(BaseModel):
    trace_id: str
    proof_hash: str
    reproducible: bool


class KtsDecision(BaseModel):
    trust_score: float
    verdict: KtsTriStateVerdict
    confidence: float
    risk_level: str


class KtsEvidenceBlock(BaseModel):
    provenance: str
    entropy: str
    statistical: str
    consensus: str


class KtsSignalBlock(BaseModel):
    prism_score: float
    neca_score: Optional[float] = None
    provenance_score: Optional[float] = None
    entropy_score: Optional[float] = None
    repetition_score: Optional[float] = None
    structure_score: Optional[float] = None


class KtsExplainability(BaseModel):
    decision_basis: List[str]
    evidence_block: KtsEvidenceBlock
    signals: KtsSignalBlock


class KtsProvenanceFlags(BaseModel):
    c2pa: bool
    signature: bool
    timestamp: bool


class KtsProvenance(BaseModel):
    source_type: str
    metadata_score: float
    flags: KtsProvenanceFlags


class KtsIdentity(BaseModel):
    issuer: str
    delegation_chain: List[str]
    token_fingerprint: str


class KtsProof(BaseModel):
    content_hash: str
    decision_hash: str
    proof_hash: str
    signature: str
    public_key: str
    key_fingerprint: str


class KtsAudit(BaseModel):
    trace_id: str
    timestamp: str
    chain_position: int
    entry_hash: str
    audit_log_ref: Optional[str] = None


class KtsPolicy(BaseModel):
    policies_applied: List[str]
    safety_bias_triggered: bool
    override_reason: Optional[str] = None


class KtsResponseV1(BaseModel):
    version: str = "KTS/v1"
    decision: KtsDecision
    explainability: KtsExplainability
    provenance: KtsProvenance
    identity: KtsIdentity
    proof: KtsProof
    audit: KtsAudit
    policy: KtsPolicy


class TrustResponse(BaseModel):
    request_id: str
    trust_score: float = Field(..., ge=0.0, le=1.0)
    verdict: Verdict
    components: ComponentScores
    trace_id: str
    transaction_proof_hash: str
    content_classification_hash: str
    audit_log_ref: str
    evaluated_at: str
    latency_ms: int = Field(..., ge=0)
    risk_verdict: Optional[str] = None
    confidence: Optional[float] = None
    risk_level: Optional[str] = None
    explanation: Optional[str] = None
    signals: Optional[RiskSignals] = None
    provenance_score: Optional[float] = None
    decision_basis: Optional[List[str]] = None
    evidence: Optional[EvidenceBlock] = None
    explainability_trace: Optional[List[str]] = None
    score_signals: Optional[ScoreSignals] = None
    proof: Optional[ProofBlock] = None
    kts: Optional[KtsResponseV1] = None
    response_mode: Optional[str] = None


# ── Canonical confidence (Phase 17 — single source of truth) ───────────────

def canonical_confidence(trust_score: float) -> float:
    """CANONICAL confidence computation. Used by ALL services.

    confidence = abs(trust_score − 0.5) × 2

    Range: [0, 1].  0 = maximum uncertainty (trust_score = 0.5).
                     1 = maximum confidence (trust_score = 0.0 or 1.0).
    """
    return min(1.0, max(0.0, abs(trust_score - 0.5) * 2.0))
