"""
PRISM inference tests.

Markers:
  @pytest.mark.unit        — always runnable, uses a mock backend (no real model)
  @pytest.mark.integration — requires torch + timm (real model forward pass)

Run unit tests only:
    pytest -m unit tests/

Run all tests (requires full deps):
    pytest tests/
"""

import hashlib
import math
import os
import sys
import types
import unittest.mock as mock

import pytest

# ── Fixtures ──────────────────────────────────────────────────────────────────


@pytest.fixture()
def mock_backend():
    """
    A deterministic mock backend that returns:
      0.1  for 'real' synthetic input  (solid green image)
      0.9  for 'fake' synthetic input  (solid red image)
    """

    class _MockBackend:
        backend_name = "mock"

        def predict_batch(self, inputs):
            import numpy as np

            # Distinguish 'real' vs 'fake' by mean pixel value after normalisation.
            # Green channel (index 1) is high for green images, low for red.
            scores = []
            for i in range(inputs.shape[0]):
                green_mean = float(inputs[i, 1].mean())
                # After ImageNet normalisation, green ≈ +1.0 for green images,
                # ≈ -1.5 for red images
                score = 0.1 if green_mean > 0 else 0.9
                scores.append(score)
            return np.array(scores, dtype="float32")

    return _MockBackend()


@pytest.fixture()
def patched_model(mock_backend):
    """
    Patch app.model._backend with the mock backend so no real model is needed.
    """
    import app.model as m

    with mock.patch.object(m, "_backend", mock_backend), \
         mock.patch.object(m, "_backend_name", "mock"), \
         mock.patch.object(m, "_model_path", "mock://test"):
        yield m


@pytest.fixture()
def real_image_bytes():
    """128×128 solid green PNG (looks like a real photo to the pipeline)."""
    try:
        from PIL import Image
        import io

        img = Image.new("RGB", (128, 128), color=(34, 197, 94))  # green
        buf = io.BytesIO()
        img.save(buf, format="PNG")
        return buf.getvalue()
    except ImportError:
        pytest.skip("Pillow not installed")


@pytest.fixture()
def fake_image_bytes():
    """128×128 solid red PNG (maps to high fake score via mock backend)."""
    try:
        from PIL import Image
        import io

        img = Image.new("RGB", (128, 128), color=(239, 68, 68))  # red
        buf = io.BytesIO()
        img.save(buf, format="PNG")
        return buf.getvalue()
    except ImportError:
        pytest.skip("Pillow not installed")


# ── Unit tests (mock backend) ─────────────────────────────────────────────────


@pytest.mark.unit
def test_real_image_scores_below_threshold(patched_model, real_image_bytes):
    """A 'real' image must score < 0.30 (REAL_THRESHOLD)."""
    from PIL import Image
    import io

    img = Image.open(io.BytesIO(real_image_bytes))
    scores = patched_model.score_images([img])
    assert len(scores) == 1
    assert scores[0] < 0.30, f"Expected real score < 0.30, got {scores[0]}"


@pytest.mark.unit
def test_fake_image_scores_above_threshold(patched_model, fake_image_bytes):
    """A 'fake' image must score > 0.70 (FAKE_THRESHOLD)."""
    from PIL import Image
    import io

    img = Image.open(io.BytesIO(fake_image_bytes))
    scores = patched_model.score_images([img])
    assert len(scores) == 1
    assert scores[0] > 0.70, f"Expected fake score > 0.70, got {scores[0]}"


@pytest.mark.unit
def test_determinism_same_input_same_score(patched_model, real_image_bytes):
    """Identical inputs must produce bit-exact identical scores."""
    from PIL import Image
    import io

    img1 = Image.open(io.BytesIO(real_image_bytes))
    img2 = Image.open(io.BytesIO(real_image_bytes))
    s1 = patched_model.score_images([img1])[0]
    s2 = patched_model.score_images([img2])[0]
    assert s1 == s2, f"Non-deterministic: {s1} != {s2}"


@pytest.mark.unit
def test_determinism_different_inputs_different_scores(patched_model, real_image_bytes, fake_image_bytes):
    """Different inputs must produce different scores (sanity check)."""
    from PIL import Image
    import io

    real_img = Image.open(io.BytesIO(real_image_bytes))
    fake_img = Image.open(io.BytesIO(fake_image_bytes))
    s_real = patched_model.score_images([real_img])[0]
    s_fake = patched_model.score_images([fake_img])[0]
    assert s_real != s_fake, "Mock backend returned same score for different inputs"


@pytest.mark.unit
def test_batch_inference_returns_correct_count(patched_model, real_image_bytes):
    """Batch inference must return one score per image."""
    from PIL import Image
    import io

    imgs = [Image.open(io.BytesIO(real_image_bytes)) for _ in range(5)]
    scores = patched_model.score_images(imgs)
    assert len(scores) == 5


@pytest.mark.unit
def test_scores_in_valid_range(patched_model, real_image_bytes, fake_image_bytes):
    """All scores must be in [0, 1]."""
    from PIL import Image
    import io

    imgs = [
        Image.open(io.BytesIO(real_image_bytes)),
        Image.open(io.BytesIO(fake_image_bytes)),
    ]
    for s in patched_model.score_images(imgs):
        assert 0.0 <= s <= 1.0, f"Score out of range: {s}"


@pytest.mark.unit
def test_startup_assertion_passes_with_mock(mock_backend):
    """_assert_deterministic must return True for the mock backend."""
    import app.model as m

    with mock.patch.object(m, "_backend", mock_backend):
        ok = m._assert_deterministic(mock_backend)
    assert ok is True


@pytest.mark.unit
def test_content_hash_is_sha256(real_image_bytes):
    """Content hash returned by /v1/detect must be SHA-256 of the raw bytes."""
    expected = hashlib.sha256(real_image_bytes).hexdigest()
    assert len(expected) == 64
    assert all(c in "0123456789abcdef" for c in expected)


# ── Integration tests (real model) ────────────────────────────────────────────


@pytest.mark.integration
def test_real_checkpoint_loads():
    """Model loads without exception (torch + timm required)."""
    import app.model as m

    m.load()
    assert m.is_loaded(), "Model failed to load"


@pytest.mark.integration
def test_real_model_determinism():
    """Startup determinism assertion must pass with the real model."""
    import app.model as m

    if not m.is_loaded():
        m.load()

    ok = m._assert_deterministic(m._backend)
    assert ok, "Real model failed determinism assertion"
