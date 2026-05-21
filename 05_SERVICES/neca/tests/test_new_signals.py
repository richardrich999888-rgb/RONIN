"""Phase 17: NECA new signal and fusion tests."""
import math
import re
from collections import Counter


# ── Inline burstiness computation (mirrors neca/signals/burstiness.py) ──────


def compute_burstiness_index(text: str) -> float:
    tokens = text.lower().split()
    if len(tokens) < 20:
        return 0.0

    freq = Counter(tokens)
    freq_values = sorted(freq.values())
    percentile_20 = freq_values[max(0, len(freq_values) // 5)]
    threshold = max(2, percentile_20)
    rare_tokens = {t for t, c in freq.items() if c <= threshold}

    inter_arrivals = []
    last_pos = None
    for i, token in enumerate(tokens):
        if token in rare_tokens:
            if last_pos is not None:
                inter_arrivals.append(i - last_pos)
            last_pos = i

    if len(inter_arrivals) < 5:
        return 0.0

    mu = sum(inter_arrivals) / len(inter_arrivals)
    variance = sum((x - mu) ** 2 for x in inter_arrivals) / len(inter_arrivals)
    sigma = math.sqrt(variance)

    denom = sigma + mu
    if denom == 0:
        return 0.0
    return (sigma - mu) / denom


# ── Inline perplexity variance (mirrors neca/signals/perplexity_variance.py) ─


def compute_perplexity_variance(text: str) -> float:
    sentences = re.split(r"[.!?]+", text)
    sentences = [s.strip() for s in sentences if len(s.strip().split()) >= 3]

    if len(sentences) < 5:
        return 0.0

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


# ── Inline NECA score computation ──────────────────────────────────────────────


def compute_neca_score(
    token_entropy: float,
    free_energy: float,
    entropy_production: float,
    burstiness: float,
    perplexity_variance: float,
) -> float:
    burstiness_norm = (burstiness + 1.0) / 2.0
    pv_norm = min(1.0, perplexity_variance)
    burstiness_ai = 1.0 - burstiness_norm
    pv_ai = 1.0 - pv_norm

    score = (
        0.15 * (1.0 - token_entropy)
        + 0.10 * free_energy
        + 0.10 * (1.0 - entropy_production)
        + 0.35 * burstiness_ai
        + 0.30 * pv_ai
    )
    return max(0.0, min(1.0, score))


# ── Tests ──────────────────────────────────────────────────────────────────────


def test_burstiness_ai_text_near_zero():
    """AI-generated text should have burstiness close to 0 (regular patterns)."""
    tokens = " ".join(["the", "cat", "sat", "on", "the", "mat"] * 20)
    b = compute_burstiness_index(tokens)
    assert -0.5 < b < 0.5


def test_burstiness_short_text_returns_zero():
    """Text with fewer than 20 tokens returns 0.0."""
    assert compute_burstiness_index("hello world") == 0.0


def test_perplexity_variance_ai_text_low():
    """AI text (uniform sentence complexity) should have low CV."""
    text = (
        "The system processes data efficiently. "
        "The model generates accurate predictions. "
        "The algorithm optimizes performance consistently. "
        "The framework handles requests reliably. "
        "The pipeline maintains stable throughput."
    )
    pv = compute_perplexity_variance(text)
    assert pv < 0.5


def test_perplexity_variance_human_text_high():
    """Human text (variable complexity) should have higher CV."""
    text = (
        "Yeah so that basically works fine now. "
        "The implementation leverages a sophisticated multi-layered architectural "
        "framework incorporating distributed consensus mechanisms across all nodes. "
        "The results were quite interesting and somewhat unexpected. "
        "I mean the thing about this particular approach is the way it fundamentally "
        "reconceptualizes information processing paradigms completely. "
        "Also it was broken yesterday morning."
    )
    pv = compute_perplexity_variance(text)
    assert pv > 0.15


def test_neca_score_deterministic():
    """compute_neca_score must be deterministic."""
    scores = [compute_neca_score(0.7, 0.5, 0.4, 0.1, 0.2) for _ in range(100)]
    assert len(set(scores)) == 1


def test_neca_score_range():
    """Score must be in [0, 1]."""
    import random
    random.seed(42)
    for _ in range(1000):
        s = compute_neca_score(
            random.random(), random.random(), random.random(),
            random.uniform(-1, 1), random.uniform(0, 1.5)
        )
        assert 0.0 <= s <= 1.0


def test_perplexity_variance_short_returns_zero():
    """Text with fewer than 5 sentences returns 0.0."""
    text = "Short text. Very short."
    assert compute_perplexity_variance(text) == 0.0
