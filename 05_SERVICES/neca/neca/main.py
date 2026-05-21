"""NECA — Non-Equilibrium Cognition Analysis service.

Port:      8087 (env: NECA_PORT)
Endpoints: POST /v1/entropy/analyze
           GET  /health

All configuration is via environment variables.

PATENT NOTE (NM-P3): NECA implements the Non-Equilibrium Index described in
PATENT_IDF_KAIRON.md §5.14 using three thermodynamic entropy signals (NM-P1,
NM-P2, NM-P3).  The fused neca_ai_score feeds into the CCVL fusion formula
with weight 0.20 (see kairon/services/ccvl/src/scoring.rs).
"""

import os
import time
from datetime import datetime, timezone

from fastapi import FastAPI
from fastapi.responses import JSONResponse

from neca.models import NecaRequest, NecaResponse, NecaSignals
from neca import scorer
from neca.signals import token_entropy, free_energy, entropy_production

app = FastAPI(title="NECA", version="0.1.0")

# Only text content is supported for entropy analysis.
SUPPORTED_CONTENT_TYPES = {"text"}


@app.get("/health")
async def health() -> JSONResponse:
    return JSONResponse({"status": "ok", "service": "neca", "version": "0.1.0"})


@app.post("/v1/entropy/analyze", response_model=NecaResponse)
async def analyze(req: NecaRequest) -> NecaResponse:
    started_at = time.monotonic()
    now = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    if req.content_type not in SUPPORTED_CONTENT_TYPES:
        elapsed = int((time.monotonic() - started_at) * 1000)
        return NecaResponse(
            request_id=req.request_id,
            neca_ai_score=0.5,
            neca_human_score=0.5,
            content_type_supported=False,
            signals=None,
            evaluated_at=now,
            processing_ms=elapsed,
        )

    text = req.raw_text or ""

    te = token_entropy.compute(text)
    fe = free_energy.compute(text)
    ep = entropy_production.compute(text)

    neca_ai, neca_human, bi, pv = scorer.compute(text)

    elapsed = int((time.monotonic() - started_at) * 1000)

    return NecaResponse(
        request_id=req.request_id,
        neca_ai_score=neca_ai,
        neca_human_score=neca_human,
        content_type_supported=True,
        signals=NecaSignals(
            token_entropy=te,
            free_energy=fe,
            entropy_production=ep,
            burstiness_index=bi,
            perplexity_variance=pv,
        ),
        evaluated_at=now,
        processing_ms=elapsed,
        burstiness_index=bi,
        perplexity_variance=pv,
    )


if __name__ == "__main__":
    import uvicorn
    port = int(os.environ.get("NECA_PORT", "8087"))
    uvicorn.run("neca.main:app", host="0.0.0.0", port=port, log_level="info")
