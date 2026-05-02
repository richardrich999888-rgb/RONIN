"""Burstiness Index — measures regularity of rare token spacing.

AI text has regular patterns (burstiness ≈ 0).
Human text is bursty (burstiness > 0.3).

B = (σ - μ) / (σ + μ)  where σ, μ are std and mean of inter-arrival times.
Range: [-1, 1]. -1 = perfectly regular, 0 = Poisson, 1 = maximally bursty.

Phase 17: structurally independent from the 3 existing NECA signals, which are
all derived from the same token probability distribution.
"""

import math
from collections import Counter
from typing import List


def compute(text: str) -> float:
    """Compute burstiness index for the given text.

    Returns 0.0 for short texts (<20 tokens) or insufficient rare-token data.
    """
    tokens = text.lower().split()
    if len(tokens) < 20:
        return 0.0

    freq = Counter(tokens)
    total = len(tokens)

    # Find "rare" tokens (bottom 20th percentile or ≤2 occurrences)
    freq_values = sorted(freq.values())
    percentile_20 = freq_values[max(0, len(freq_values) // 5)]
    threshold = max(2, percentile_20)
    rare_tokens = {t for t, c in freq.items() if c <= threshold}

    # Compute inter-arrival times for rare tokens
    inter_arrivals: List[int] = []
    last_pos = None
    for i, token in enumerate(tokens):
        if token in rare_tokens:
            if last_pos is not None:
                inter_arrivals.append(i - last_pos)
            last_pos = i

    if len(inter_arrivals) < 5:
        return 0.0  # insufficient data

    mu = sum(inter_arrivals) / len(inter_arrivals)
    variance = sum((x - mu) ** 2 for x in inter_arrivals) / len(inter_arrivals)
    sigma = math.sqrt(variance)

    denom = sigma + mu
    if denom == 0:
        return 0.0

    return (sigma - mu) / denom
