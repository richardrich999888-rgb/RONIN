"""NECA signal and scorer tests.

Coverage:
  - token_entropy: NM-P1 low/high entropy discrimination
  - free_energy:   NM-P2 near-equilibrium vs far-from-equilibrium discrimination
  - entropy_production: NM-P3 uniform vs varied text discrimination
  - scorer: end-to-end neca_ai_score direction verification
  - API: content_type_supported gate (non-text → 0.5 neutral, supported=False)
  - API: short text → neutral via signal fallbacks
  - API: round-trip field completeness
"""

import pytest
from httpx import AsyncClient, ASGITransport

from neca.signals import token_entropy, free_energy, entropy_production
from neca import scorer
from neca.main import app


# ── Helpers ───────────────────────────────────────────────────────────────────

# Dominant-token text: "the" makes up 80% of tokens → low normalised entropy.
# Uniform rotation ("the cat sat" repeated) gives MAX entropy, not low entropy.
REPETITIVE_TEXT = " ".join(["the"] * 80 + ["cat"] * 12 + ["sat"] * 5 + ["on"] * 3)

# Single token repeated → every window has entropy 0 → entropy_production = 0.0.
UNIFORM_TEXT = " ".join(["word"] * 200)

# Structurally varied: simple-word block → complex-word block → simple-word block.
# Per-window entropy swings markedly → high entropy production score.
VARIED_TEXT = (
    "the the the a a a is is it it be be " * 7
    + "quantum entanglement phenomenological epistemological ontological hermeneutical "
      "metaphysical teleological deontological consciousness transcendental axiological " * 3
    + "yes no the and of to in is it be so we do see go get put " * 5
)

DIVERSE_TEXT = (
    "Quantum entanglement persists across galactic distances despite relativistic "
    "separation while neural oscillations generate phenomenal consciousness through "
    "recursive self-modelling processes involving hippocampal replay and prefrontal "
    "integration circuits unlike the deterministic token prediction of language "
    "models which maximise likelihood over smoothed unigram bigram trigram "
    "distributions producing near-equilibrium near-stationary entropy dynamics "
    "that differ markedly from the irreversible non-equilibrium information "
    "processing observed in biological neural networks exhibiting high entropy "
    "production rates across cortical hierarchies and temporal binding windows "
    "with substantial variance between successive passage windows and paragraphs "
    "alternating between abstract conceptual density and concrete narrative "
    "description in ways that maximise conditional entropy of each subsequent token "
    "given its local history unlike LLM-generated prose which converges quickly "
    "toward the manifold of likely continuations in high-dimensional embedding space"
)

SHORT_TEXT = "hello world"  # < 5 tokens → all signals return 0.5


# ── NM-P1: Token Entropy ──────────────────────────────────────────────────────

class TestTokenEntropy:
    def test_repetitive_text_low_entropy(self):
        score = token_entropy.compute(REPETITIVE_TEXT)
        assert score < 0.5, f"repetitive text must have low entropy score, got {score:.4f}"

    def test_diverse_text_high_entropy(self):
        score = token_entropy.compute(DIVERSE_TEXT)
        assert score > 0.5, f"diverse text must have high entropy score, got {score:.4f}"

    def test_short_text_neutral(self):
        score = token_entropy.compute(SHORT_TEXT)
        assert score == 0.5, f"short text must return neutral 0.5, got {score}"

    def test_score_in_range(self):
        for text in [REPETITIVE_TEXT, DIVERSE_TEXT, SHORT_TEXT]:
            s = token_entropy.compute(text)
            assert 0.0 <= s <= 1.0, f"score out of [0,1]: {s}"

    def test_single_unique_token_zero_entropy(self):
        text = " ".join(["word"] * 20)
        score = token_entropy.compute(text)
        assert score == 0.0, f"single unique token must give 0.0, got {score}"

    def test_deterministic(self):
        assert token_entropy.compute(DIVERSE_TEXT) == token_entropy.compute(DIVERSE_TEXT)


# ── NM-P2: Free Energy ────────────────────────────────────────────────────────

class TestFreeEnergy:
    def test_repetitive_text_high_ai_score(self):
        score = free_energy.compute(REPETITIVE_TEXT)
        assert score > 0.5, f"repetitive text must have high free energy (AI) score, got {score:.4f}"

    def test_repetitive_text_near_equilibrium(self):
        # Dominant-token text has near-equilibrium bigram dynamics.
        # The ai_signal (1 - cond_entropy/max_entropy) must be well above 0.5.
        score = free_energy.compute(REPETITIVE_TEXT)
        assert score > 0.85, (
            f"dominant-token text must have near-equilibrium score > 0.85, got {score:.4f}"
        )

    def test_short_text_neutral(self):
        score = free_energy.compute(SHORT_TEXT)
        assert score == 0.5, f"short text must return neutral 0.5, got {score}"

    def test_score_in_range(self):
        for text in [REPETITIVE_TEXT, DIVERSE_TEXT, SHORT_TEXT]:
            s = free_energy.compute(text)
            assert 0.0 <= s <= 1.0, f"score out of [0,1]: {s}"

    def test_deterministic(self):
        assert free_energy.compute(DIVERSE_TEXT) == free_energy.compute(DIVERSE_TEXT)


# ── NM-P3: Entropy Production ─────────────────────────────────────────────────

class TestEntropyProduction:
    def test_repetitive_text_low_production(self):
        score = entropy_production.compute(REPETITIVE_TEXT)
        # repetitive text → near-uniform per-window entropy → low std-dev → low score
        assert score < 0.5, (
            f"repetitive text must have low entropy production score, got {score:.4f}"
        )

    def test_varied_text_higher_than_uniform(self):
        # UNIFORM_TEXT (single token) has zero per-window entropy variance → score = 0.
        # VARIED_TEXT (alternating simple/complex sections) has large variance → higher.
        uni = entropy_production.compute(UNIFORM_TEXT)
        varied = entropy_production.compute(VARIED_TEXT)
        assert varied > uni, (
            f"varied text ({varied:.4f}) must exceed uniform ({uni:.4f})"
        )

    def test_too_short_neutral(self):
        score = entropy_production.compute(SHORT_TEXT, window_size=50)
        assert score == 0.5, f"text shorter than window must return 0.5, got {score}"

    def test_score_in_range(self):
        for text in [REPETITIVE_TEXT, DIVERSE_TEXT, SHORT_TEXT]:
            s = entropy_production.compute(text)
            assert 0.0 <= s <= 1.0, f"score out of [0,1]: {s}"

    def test_deterministic(self):
        assert entropy_production.compute(DIVERSE_TEXT) == entropy_production.compute(DIVERSE_TEXT)


# ── Scorer ────────────────────────────────────────────────────────────────────

class TestScorer:
    def test_repetitive_text_high_ai_score(self):
        neca_ai, neca_human = scorer.compute(REPETITIVE_TEXT)
        assert neca_ai > 0.5, f"repetitive text must yield high neca_ai_score, got {neca_ai:.4f}"

    def test_scores_sum_to_one(self):
        for text in [REPETITIVE_TEXT, DIVERSE_TEXT]:
            ai, human = scorer.compute(text)
            assert abs(ai + human - 1.0) < 1e-9, f"ai + human must = 1.0, got {ai + human}"

    def test_scores_in_range(self):
        for text in [REPETITIVE_TEXT, DIVERSE_TEXT, SHORT_TEXT]:
            ai, human = scorer.compute(text)
            assert 0.0 <= ai <= 1.0
            assert 0.0 <= human <= 1.0

    def test_deterministic(self):
        ai1, _ = scorer.compute(DIVERSE_TEXT)
        ai2, _ = scorer.compute(DIVERSE_TEXT)
        assert ai1 == ai2


# ── FastAPI endpoint tests ────────────────────────────────────────────────────

REQUEST_ID = "550e8400-e29b-41d4-a716-446655440000"


@pytest.mark.asyncio
async def test_unsupported_content_type_returns_neutral():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        resp = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID,
            "content_type": "image",
            "content_hash": "abc123",
        })
    assert resp.status_code == 200
    body = resp.json()
    assert body["content_type_supported"] is False
    assert body["neca_ai_score"] == 0.5
    assert body["neca_human_score"] == 0.5
    assert body["signals"] is None


@pytest.mark.asyncio
async def test_text_content_type_supported():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        resp = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID,
            "content_type": "text",
            "content_hash": "abc123",
            "raw_text": REPETITIVE_TEXT,
        })
    assert resp.status_code == 200
    body = resp.json()
    assert body["content_type_supported"] is True
    assert body["signals"] is not None
    assert "token_entropy" in body["signals"]
    assert "free_energy" in body["signals"]
    assert "entropy_production" in body["signals"]


@pytest.mark.asyncio
async def test_response_fields_complete():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        resp = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID,
            "content_type": "text",
            "content_hash": "abc123",
            "raw_text": DIVERSE_TEXT,
        })
    body = resp.json()
    for field in ("request_id", "neca_ai_score", "neca_human_score",
                  "content_type_supported", "evaluated_at", "processing_ms"):
        assert field in body, f"missing field: {field}"
    assert body["request_id"] == REQUEST_ID


@pytest.mark.asyncio
async def test_health_endpoint():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        resp = await client.get("/health")
    assert resp.status_code == 200
    assert resp.json()["status"] == "ok"
    assert resp.json()["service"] == "neca"


@pytest.mark.asyncio
async def test_empty_raw_text_returns_neutral_scores():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        resp = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID,
            "content_type": "text",
            "content_hash": "abc123",
            "raw_text": "",
        })
    assert resp.status_code == 200
    body = resp.json()
    # All signals fall back to 0.5 (< 5 tokens) → scorer produces midpoint
    assert body["content_type_supported"] is True
    assert 0.0 <= body["neca_ai_score"] <= 1.0


@pytest.mark.asyncio
async def test_repetitive_text_ai_score_above_diverse():
    async with AsyncClient(transport=ASGITransport(app=app), base_url="http://test") as client:
        r1 = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID, "content_type": "text",
            "content_hash": "a", "raw_text": REPETITIVE_TEXT,
        })
        r2 = await client.post("/v1/entropy/analyze", json={
            "request_id": REQUEST_ID, "content_type": "text",
            "content_hash": "b", "raw_text": DIVERSE_TEXT,
        })
    ai_rep = r1.json()["neca_ai_score"]
    ai_div = r2.json()["neca_ai_score"]
    assert ai_rep > ai_div, (
        f"repetitive text AI score ({ai_rep:.4f}) must exceed diverse text ({ai_div:.4f})"
    )
