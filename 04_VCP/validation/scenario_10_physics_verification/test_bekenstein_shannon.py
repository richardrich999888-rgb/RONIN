"""
Scenario 10 — Physics Layers 3-4: Bekenstein Bound + Shannon Channel.

Proves: Bekenstein bound limits max information in a physical region,
Shannon channel theory sets minimum proof sizes.
"""
import math
import pytest

from conftest import (
    PI, PLANCK_HBAR, SPEED_OF_LIGHT, LN_2,
    compute_bekenstein_bound, compute_min_proof_size,
)


class TestBekensteinBound:
    """Max bits = (2πRE) / (ℏc ln2)."""

    def test_positive_result(self):
        bits = compute_bekenstein_bound(0.01, 100.0)
        assert bits > 0

    def test_linear_in_radius(self):
        b1 = compute_bekenstein_bound(1.0, 100.0)
        b2 = compute_bekenstein_bound(2.0, 100.0)
        assert abs(b2 / b1 - 2.0) < 1e-10

    def test_linear_in_energy(self):
        b1 = compute_bekenstein_bound(1.0, 100.0)
        b2 = compute_bekenstein_bound(1.0, 200.0)
        assert abs(b2 / b1 - 2.0) < 1e-10

    def test_known_formula(self):
        r, e = 0.1, 1000.0
        expected = (2.0 * PI * r * e) / (PLANCK_HBAR * SPEED_OF_LIGHT * LN_2)
        result = compute_bekenstein_bound(r, e)
        assert abs(result - expected) < 1.0  # Huge number, rel error

    def test_gpu_server(self):
        """A 0.5m radius server with 2000W → enormous bit capacity."""
        bits = compute_bekenstein_bound(0.5, 2000.0)
        # ~2.87e29 bits — vastly more than any model
        assert bits > 1e28

    def test_rejects_non_positive(self):
        with pytest.raises(ValueError):
            compute_bekenstein_bound(0.0, 100.0)
        with pytest.raises(ValueError):
            compute_bekenstein_bound(1.0, 0.0)
        with pytest.raises(ValueError):
            compute_bekenstein_bound(-1.0, 100.0)

    def test_model_capacity(self):
        """7B params × 16 bits = 112 billion bits. Must fit in Bekenstein."""
        model_bits = 7_000_000_000 * 16
        # Server: radius 0.3m, energy 500W
        capacity = compute_bekenstein_bound(0.3, 500.0)
        assert capacity > model_bits


class TestShannonMinProofSize:
    """L >= ceil(log2(1/p_fa)) + ceil(log2(1/p_fr))."""

    def test_equal_probabilities(self):
        """p_fa = p_fr = 0.01 → ceil(log2(100)) + ceil(log2(100)) = 7 + 7 = 14."""
        result = compute_min_proof_size(0.01, 0.01)
        assert result == 14

    def test_asymmetric(self):
        """p_fa = 0.001, p_fr = 0.1 → ceil(log2(1000)) + ceil(log2(10)) = 10 + 4 = 14."""
        result = compute_min_proof_size(0.001, 0.1)
        assert result == 14

    def test_very_stringent(self):
        """p_fa = 1e-9, p_fr = 1e-9 → 30 + 30 = 60 bits."""
        result = compute_min_proof_size(1e-9, 1e-9)
        assert result == 60

    def test_relaxed(self):
        """p_fa = 0.5, p_fr = 0.5 → ceil(log2(2)) + ceil(log2(2)) = 1 + 1 = 2."""
        result = compute_min_proof_size(0.5, 0.5)
        assert result == 2

    def test_monotonic_in_stringency(self):
        """Tighter requirements → larger proof."""
        s1 = compute_min_proof_size(0.1, 0.1)
        s2 = compute_min_proof_size(0.01, 0.01)
        s3 = compute_min_proof_size(0.001, 0.001)
        assert s1 <= s2 <= s3

    def test_rejects_boundary(self):
        with pytest.raises(ValueError):
            compute_min_proof_size(0.0, 0.5)
        with pytest.raises(ValueError):
            compute_min_proof_size(0.5, 1.0)
        with pytest.raises(ValueError):
            compute_min_proof_size(-0.1, 0.5)
