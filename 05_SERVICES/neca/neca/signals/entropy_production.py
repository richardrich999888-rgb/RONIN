"""NM-P3: Entropy Production Rate Signal.

In non-equilibrium thermodynamics, entropy production σ = dS/dt > 0 for all
irreversible processes.  Applied to text:

  - Human writing exhibits HIGH entropy production: local entropy fluctuates
    significantly from passage to passage (non-equilibrium dynamics).
  - AI text exhibits LOW entropy production: the per-window entropy is nearly
    stationary (near-equilibrium, smooth token statistics).

We approximate dS/dt by:
  1. Sliding a window of `window_size` tokens over the text (50 % overlap).
  2. Computing Shannon entropy for each window.
  3. Taking the standard deviation of the resulting entropy time series.
  4. Normalising by log2(window_size) / 2 (empirical maximum std-dev).

Returns a score ∈ [0, 1] where:
    HIGH (near 1.0) = large entropy variation across windows = human-like.
    LOW  (near 0.0) = near-zero entropy production           = AI-like.

A neutral value of 0.5 is returned when the text is too short for windowed
analysis (fewer than `window_size` tokens).

PATENT NOTE (NM-P3): Non-equilibrium entropy production rate as an AI-detection
signal is the novel Non-Equilibrium Index at the core of the NECA service.  Its
integration into the CCVL fusion formula (weight 0.20) is covered by patent
claim NM-P3 in PATENT_IDF_KAIRON.md.
"""

import math
from collections import Counter
from typing import List


def _window_entropy(tokens: List[str]) -> float:
    n = len(tokens)
    if n == 0:
        return 0.0
    counts = Counter(tokens)
    h = 0.0
    for count in counts.values():
        p = count / n
        h -= p * math.log2(p)
    return h


def compute(text: str, window_size: int = 50) -> float:
    """Return entropy production score ∈ [0, 1].

    HIGH = large entropy variation across windows = human-like.
    LOW  = near-equilibrium (near-zero production) = AI-like.
    """
    tokens = text.lower().split()
    n = len(tokens)

    if n < window_size:
        return 0.5  # too short for windowed analysis → neutral

    step = max(1, window_size // 2)  # 50 % overlap
    entropies: List[float] = []
    for start in range(0, n - window_size + 1, step):
        window = tokens[start : start + window_size]
        entropies.append(_window_entropy(window))

    if len(entropies) < 2:
        return 0.5

    mean_h = sum(entropies) / len(entropies)
    variance = sum((h - mean_h) ** 2 for h in entropies) / len(entropies)
    std_h = math.sqrt(variance)

    # Normalise: empirical maximum std-dev ≈ log2(window_size) / 2
    max_std = math.log2(window_size) / 2.0 if window_size > 1 else 1.0
    if max_std == 0.0:
        return 0.5

    return min(std_h / max_std, 1.0)
