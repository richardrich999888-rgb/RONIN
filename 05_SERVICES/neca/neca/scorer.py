"""NECA fusion scorer — Phase 17.

Combines five entropy/statistical signals into a single neca_ai_score.

Signal semantics and fusion weights:
    token_entropy       (NM-P1) — HIGH = human-like → INVERTED  — weight 0.15
    free_energy         (NM-P2) — HIGH = AI-like    → DIRECT    — weight 0.10
    entropy_production  (NM-P3) — HIGH = human-like → INVERTED  — weight 0.10
    burstiness_index    (Phase 17) — HIGH = human-like → INVERTED — weight 0.35
    perplexity_variance (Phase 17) — HIGH = human-like → INVERTED — weight 0.30

Phase 17: burstiness and perplexity_variance are structurally independent from
the original 3 signals (which are all derived from the same token probability
distribution).  Independent signals get higher weights because they provide
non-redundant information.

PATENT NOTE (NM-P3): The combination of NM-P1, NM-P2, and NM-P3 into a single
weighted Non-Equilibrium Index is the novel architecture of the NECA service.
Its integration into CCVL fusion (weight 0.20) is the multi-signal composition
covered by PATENT_IDF_KAIRON.md §5.14.
"""

from neca.signals import token_entropy, free_energy, entropy_production
from neca.signals import burstiness, perplexity_variance

# Phase 17: Updated weights — independent signals prioritized
WEIGHT_TOKEN_ENTROPY  = 0.15
WEIGHT_FREE_ENERGY    = 0.10
WEIGHT_ENTROPY_PROD   = 0.10
WEIGHT_BURSTINESS     = 0.35
WEIGHT_PERPLEXITY_VAR = 0.30


def compute(text: str) -> tuple:
    """Return (neca_ai_score, neca_human_score, burstiness_index, pv).

    neca_ai_score:    0.0 = human-like entropy dynamics, 1.0 = AI-like.
    neca_human_score: complement of neca_ai_score (1.0 - neca_ai_score).
    burstiness_index: raw burstiness for response metadata.
    pv:               raw perplexity variance for response metadata.
    """
    te = token_entropy.compute(text)            # HIGH = human-like
    fe = free_energy.compute(text)              # HIGH = AI-like
    ep = entropy_production.compute(text)       # HIGH = human-like
    bi = burstiness.compute(text)               # HIGH = human-like (bursty)
    pv = perplexity_variance.compute(text)      # HIGH = human-like (variable)

    # Normalize burstiness from [-1, 1] to [0, 1]
    burstiness_norm = (bi + 1.0) / 2.0

    # Normalize perplexity_variance from [0, ~1.5] to [0, 1]
    pv_norm = min(1.0, pv)

    # For AI detection: LOWER burstiness and LOWER perplexity_variance = more AI
    burstiness_ai = 1.0 - burstiness_norm
    pv_ai = 1.0 - pv_norm

    neca_ai = (
        WEIGHT_TOKEN_ENTROPY  * (1.0 - te)    # invert: low entropy = AI
      + WEIGHT_FREE_ENERGY    * fe             # direct: high free energy = AI
      + WEIGHT_ENTROPY_PROD   * (1.0 - ep)    # invert: low production = AI
      + WEIGHT_BURSTINESS     * burstiness_ai  # invert: regular spacing = AI
      + WEIGHT_PERPLEXITY_VAR * pv_ai          # invert: uniform fluency = AI
    )
    neca_ai = max(0.0, min(1.0, neca_ai))
    return neca_ai, 1.0 - neca_ai, bi, pv
