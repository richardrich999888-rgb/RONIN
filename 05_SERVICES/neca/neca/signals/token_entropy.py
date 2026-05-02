"""NM-P1: Token Entropy Signal.

Computes Shannon entropy over the word-token distribution.

High entropy → diverse vocabulary → human-like → returns HIGH value (near 1.0).
Low entropy  → repetitive tokens → AI-like    → returns LOW value (near 0.0).

The score is normalised to [0, 1] by dividing by log2(vocab_size).
A neutral value of 0.5 is returned when there are fewer than 5 tokens.

PATENT NOTE (NM-P1): Token-level Shannon entropy as an AI-detection signal
is the first of three thermodynamic entropy features in the NECA Non-Equilibrium
Index.  The novelty lies in its composition with NM-P2 and NM-P3 in the CCVL
fusion layer (see ccvl/src/scoring.rs).
"""

import math
from collections import Counter
from typing import List


def _tokenize(text: str) -> List[str]:
    return text.lower().split()


def compute(text: str) -> float:
    """Return token entropy score ∈ [0, 1].

    HIGH (near 1.0) = diverse vocabulary = human-like.
    LOW  (near 0.0) = repetitive/uniform = AI-like.
    """
    tokens = _tokenize(text)
    n = len(tokens)
    if n < 5:
        return 0.5  # insufficient data → neutral

    counts = Counter(tokens)
    vocab_size = len(counts)

    entropy = 0.0
    for count in counts.values():
        p = count / n
        entropy -= p * math.log2(p)

    max_entropy = math.log2(vocab_size) if vocab_size > 1 else 1.0
    if max_entropy == 0.0:
        return 0.0

    return min(entropy / max_entropy, 1.0)
