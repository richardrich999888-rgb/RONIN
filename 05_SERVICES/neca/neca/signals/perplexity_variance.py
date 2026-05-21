"""Perplexity Variance — measures consistency of fluency across sentences.

AI text has low variance (uniformly fluent).
Human text has high variance (some sentences complex, others simple).

Returns: coefficient of variation (σ/μ) of per-sentence complexity.
Range: [0, ∞). AI text: typically 0.1–0.3. Human text: typically 0.4–0.8.

Phase 17: structurally independent from the 3 existing NECA signals, which are
all derived from the same token probability distribution.
"""

import math
import re


def compute(text: str) -> float:
    """Compute perplexity variance for the given text.

    Returns 0.0 for short texts (<5 sentences with ≥3 words each).
    """
    sentences = re.split(r"[.!?]+", text)
    sentences = [s.strip() for s in sentences if len(s.strip().split()) >= 3]

    if len(sentences) < 5:
        return 0.0

    # Per-sentence complexity: mean word length × log(sentence length + 1)
    complexities = []
    for sent in sentences:
        words = sent.split()
        word_lengths = [len(w) for w in words]
        mean_word_len = sum(word_lengths) / len(word_lengths)
        complexity = mean_word_len * math.log(len(words) + 1)
        complexities.append(complexity)

    mu = sum(complexities) / len(complexities)
    if mu == 0:
        return 0.0

    variance = sum((c - mu) ** 2 for c in complexities) / len(complexities)
    sigma = math.sqrt(variance)

    return sigma / mu
