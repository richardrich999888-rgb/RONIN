"""NM-P2: Variational Free Energy Signal.

Models a Helmholtz free energy analog for text sequences:

    F_analog = 1 - H(T_{n+1} | T_n) / H_max

where H(T_{n+1} | T_n) is the bigram conditional entropy:
    H(bigrams) - H(unigrams)

AI text has near-equilibrium bigram statistics (low conditional entropy) because
the token transition matrix is smooth and predictable.  Human text has higher
conditional entropy (far-from-equilibrium transitions).

Returns a score ∈ [0, 1] where:
    HIGH (near 1.0) = near-equilibrium (low conditional entropy) = AI-like.
    LOW  (near 0.0) = far from equilibrium                       = human-like.

A neutral value of 0.5 is returned when there are fewer than 10 tokens
(insufficient bigram statistics).

PATENT NOTE (NM-P2): Bigram conditional entropy as a proxy for variational
free energy is the second thermodynamic signal in the NECA Non-Equilibrium Index.
"""

import math
from collections import Counter
from typing import List


def _tokenize(text: str) -> List[str]:
    return text.lower().split()


def compute(text: str) -> float:
    """Return free energy score ∈ [0, 1].

    HIGH = near-equilibrium (AI-like).
    LOW  = far from equilibrium (human-like).
    """
    tokens = _tokenize(text)
    n = len(tokens)
    if n < 10:
        return 0.5  # insufficient bigram data → neutral

    counts = Counter(tokens)
    vocab_size = len(counts)

    # Unigram entropy H(T)
    unigram_entropy = 0.0
    for count in counts.values():
        p = count / n
        unigram_entropy -= p * math.log2(p)

    # Bigram entropy H(T_{n}, T_{n+1})
    bigrams = list(zip(tokens[:-1], tokens[1:]))
    n_bigrams = len(bigrams)
    bigram_counts = Counter(bigrams)

    bigram_entropy = 0.0
    for count in bigram_counts.values():
        p = count / n_bigrams
        bigram_entropy -= p * math.log2(p)

    # Conditional entropy H(T_{n+1} | T_n) = H(bigrams) - H(unigrams)
    # Clamp to [0, ∞) to guard against numerical noise
    conditional_entropy = max(0.0, bigram_entropy - unigram_entropy)

    # Normalise by log2(vocab_size) — theoretical upper bound for conditional entropy
    max_entropy = math.log2(vocab_size) if vocab_size > 1 else 1.0
    if max_entropy == 0.0:
        return 0.5

    # Near-equilibrium = low conditional entropy → HIGH AI score
    ai_signal = 1.0 - min(conditional_entropy / max_entropy, 1.0)
    return float(ai_signal)
