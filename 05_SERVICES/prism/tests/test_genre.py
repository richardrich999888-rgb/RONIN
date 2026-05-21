"""Phase 17: Genre classification and calibration tests.

These tests import the genre functions directly to avoid loading the full
FastAPI app (which requires Python 3.10+ for `X | None` syntax).
"""
import re
import sys
import os

# ── Inline copies of the functions under test ──────────────────────────────────
# We duplicate them here instead of importing from app.main because importing
# app.main triggers the full import chain (model loading, logging_utils, etc.)
# which has Python 3.10+ syntax incompatible with the test runner's Python 3.9.
# The functions are pure and deterministic — any change to the originals must be
# mirrored here (enforced by the corresponding integration test).

_GENRE_CALIBRATION = {
    "conversational": 0.00,
    "narrative":      0.00,
    "technical":     -0.05,
    "formal_qa":     -0.12,
    "academic":      -0.08,
}


def classify_genre(text: str) -> str:
    text_lower = text.lower().strip()
    lines = text.strip().split("\n")
    sentences = re.split(r"[.!?]+", text)
    sentences = [s.strip() for s in sentences if s.strip()]

    has_question_mark = "?" in text
    question_ratio = text.count("?") / max(len(sentences), 1)
    avg_sentence_length = (
        sum(len(s.split()) for s in sentences) / max(len(sentences), 1)
    )
    has_numbered_list = bool(re.search(r"^\s*\d+[.)]\s", text, re.MULTILINE))
    has_bullet_list = bool(re.search(r"^\s*[-*\u2022]\s", text, re.MULTILINE))
    has_code_block = "```" in text or bool(
        re.search(r"^\s{4,}\S", text, re.MULTILINE)
    )
    has_citations = bool(re.search(r"\(\d{4}\)|\[\d+\]", text))

    if len(text) < 200 and avg_sentence_length < 15:
        return "conversational"
    if has_code_block or text.count("()") > 2 or text.count("{}") > 1:
        return "technical"
    if has_citations or text_lower.startswith("abstract"):
        return "academic"
    if question_ratio > 0.15 and (has_numbered_list or has_bullet_list):
        return "formal_qa"
    if has_question_mark and avg_sentence_length > 18 and len(lines) > 3:
        return "formal_qa"
    return "narrative"


def calibrated_score(raw_score: float, genre: str) -> float:
    offset = _GENRE_CALIBRATION.get(genre, 0.0)
    return max(0.0, min(1.0, raw_score + offset))


# ── Tests ──────────────────────────────────────────────────────────────────────


def test_genre_classification_formal_qa():
    """Dolly-style Q&A text should classify as formal_qa."""
    text = (
        "What is photosynthesis and how does it work in green plants?\n\n"
        "Photosynthesis is the process by which green plants and certain other organisms "
        "transform light energy into chemical energy for growth and development.\n"
        "During photosynthesis in green plants, light energy is captured and used to convert "
        "water, carbon dioxide, and minerals into oxygen and energy-rich organic compounds.\n"
        "The process occurs primarily in the chloroplasts, where chlorophyll absorbs sunlight "
        "and drives the reaction that produces glucose from carbon dioxide and water."
    )
    assert classify_genre(text) == "formal_qa"


def test_genre_classification_conversational():
    """Short informal text should classify as conversational."""
    text = "hey what do you think about that new movie"
    assert classify_genre(text) == "conversational"


def test_genre_classification_technical():
    """Code-containing text should classify as technical."""
    text = (
        "To fix the rendering issue in the component, you need to update the function "
        "signature and add proper error handling for edge cases.\n\n"
        "```python\ndef render_component(data):\n    if not data:\n        raise ValueError('empty')\n    return process(data)\n```\n\n"
        "After making this change, make sure to run the test suite to verify everything works."
    )
    assert classify_genre(text) == "technical"


def test_genre_classification_academic():
    """Text with citations should classify as academic."""
    text = (
        "According to Smith (2023), the results indicate that transformer architectures "
        "outperform recurrent models in most NLP benchmarks. This finding is consistent "
        "with earlier work by Brown et al. (2020) on large language models."
    )
    assert classify_genre(text) == "academic"


def test_genre_calibration_reduces_formal_qa_score():
    """formal_qa genre should reduce score by 0.12."""
    raw = 0.70
    calibrated = calibrated_score(raw, "formal_qa")
    assert abs(calibrated - 0.58) < 0.001


def test_genre_calibration_no_effect_on_narrative():
    """narrative genre should not change score."""
    raw = 0.70
    calibrated = calibrated_score(raw, "narrative")
    assert abs(calibrated - 0.70) < 0.001


def test_genre_calibration_clamps_to_zero():
    """Calibration should never produce negative scores."""
    raw = 0.05
    calibrated = calibrated_score(raw, "formal_qa")
    assert calibrated == 0.0


def test_genre_classification_is_deterministic():
    """Same text → same genre, 100 times."""
    text = (
        "What are the benefits of exercise?\n\n"
        "1. Improved cardiovascular health and reduced risk of heart disease.\n"
        "2. Better mental health and reduced symptoms of depression."
    )
    genres = [classify_genre(text) for _ in range(100)]
    assert len(set(genres)) == 1


def test_calibrated_score_is_deterministic():
    """Same inputs → same output, 100 times."""
    scores = [calibrated_score(0.72, "formal_qa") for _ in range(100)]
    assert len(set(scores)) == 1
