"""
Scenario 01 — CognoPrint Model Fingerprint Verification.

Proves: statistical fingerprints (Mahalanobis distance) distinguish
genuine model outputs from impersonator outputs.
"""
import math
import pytest

from conftest import (
    vcp_commit_sha256, compute_pearson_correlation,
    kl_divergence, symmetric_kl, softmax,
)


def mahalanobis_distance_2d(x: list[float], mean: list[float],
                             inv_cov: list[list[float]]) -> float:
    """Mahalanobis distance for 2D case: sqrt((x-μ)ᵀ Σ⁻¹ (x-μ))."""
    diff = [x[i] - mean[i] for i in range(2)]
    # (diff)^T @ inv_cov @ diff
    temp = [sum(inv_cov[i][j] * diff[j] for j in range(2)) for i in range(2)]
    return math.sqrt(sum(diff[i] * temp[i] for i in range(2)))


def cholesky_2x2(a: float, b: float, d: float) -> tuple[float, float, float]:
    """Cholesky for [[a, b], [b, d]] → L = [[l11, 0], [l21, l22]]."""
    l11 = math.sqrt(a)
    l21 = b / l11
    l22 = math.sqrt(d - l21 * l21)
    return l11, l21, l22


def invert_2x2_spd(a: float, b: float, d: float) -> list[list[float]]:
    """Invert 2x2 symmetric positive-definite matrix via Cholesky."""
    l11, l21, l22 = cholesky_2x2(a, b, d)
    # L^{-1}
    li11 = 1.0 / l11
    li21 = -l21 / (l11 * l22)
    li22 = 1.0 / l22
    # Σ⁻¹ = (L^{-1})^T @ L^{-1}
    inv = [[0.0, 0.0], [0.0, 0.0]]
    inv[0][0] = li11 * li11 + li21 * li21
    inv[0][1] = li21 * li22
    inv[1][0] = li21 * li22
    inv[1][1] = li22 * li22
    return inv


class TestMahalanobisDistance:
    """Mahalanobis distance for CognoPrint model fingerprinting."""

    def test_identity_covariance(self):
        """With identity Σ⁻¹, Mahalanobis = Euclidean."""
        x = [3.0, 4.0]
        mean = [0.0, 0.0]
        inv_cov = [[1.0, 0.0], [0.0, 1.0]]
        d = mahalanobis_distance_2d(x, mean, inv_cov)
        assert abs(d - 5.0) < 1e-10  # sqrt(9 + 16) = 5

    def test_zero_distance(self):
        x = [2.0, 3.0]
        inv_cov = [[1.0, 0.0], [0.0, 1.0]]
        d = mahalanobis_distance_2d(x, x, inv_cov)
        assert abs(d) < 1e-10

    def test_scaled_covariance(self):
        """Diagonal Σ = [[4, 0], [0, 9]] → Σ⁻¹ = [[0.25, 0], [0, 1/9]]."""
        x = [2.0, 3.0]
        mean = [0.0, 0.0]
        inv_cov = [[0.25, 0.0], [0.0, 1.0 / 9.0]]
        d = mahalanobis_distance_2d(x, mean, inv_cov)
        expected = math.sqrt(2.0**2 * 0.25 + 3.0**2 / 9.0)
        assert abs(d - expected) < 1e-10


class TestCholeskyInversion:
    """Cholesky decomposition and SPD matrix inversion."""

    def test_identity_roundtrip(self):
        inv = invert_2x2_spd(1.0, 0.0, 1.0)
        assert abs(inv[0][0] - 1.0) < 1e-10
        assert abs(inv[0][1]) < 1e-10
        assert abs(inv[1][0]) < 1e-10
        assert abs(inv[1][1] - 1.0) < 1e-10

    def test_diagonal_inversion(self):
        """Σ = [[4, 0], [0, 9]] → Σ⁻¹ = [[0.25, 0], [0, 1/9]]."""
        inv = invert_2x2_spd(4.0, 0.0, 9.0)
        assert abs(inv[0][0] - 0.25) < 1e-10
        assert abs(inv[1][1] - 1.0 / 9.0) < 1e-10

    def test_general_spd_roundtrip(self):
        """[[2, 1], [1, 3]] * inv ≈ I."""
        inv = invert_2x2_spd(2.0, 1.0, 3.0)
        # A * A^{-1}
        a, b, d = 2.0, 1.0, 3.0
        r00 = a * inv[0][0] + b * inv[1][0]
        r01 = a * inv[0][1] + b * inv[1][1]
        r10 = b * inv[0][0] + d * inv[1][0]
        r11 = b * inv[0][1] + d * inv[1][1]
        assert abs(r00 - 1.0) < 1e-10
        assert abs(r01) < 1e-10
        assert abs(r10) < 1e-10
        assert abs(r11 - 1.0) < 1e-10


class TestCognoPrintSubstitutionDetection:
    """End-to-end: genuine model fingerprint vs. impersonator."""

    def test_genuine_model_low_distance(self):
        """Responses from the genuine model cluster near the mean."""
        mean = [0.5, 0.3]
        inv_cov = invert_2x2_spd(0.01, 0.0, 0.01)
        genuine = [0.51, 0.29]
        d = mahalanobis_distance_2d(genuine, mean, inv_cov)
        assert d < 3.0  # Within 3σ

    def test_impersonator_high_distance(self):
        """Different model's outputs are far from the fingerprint mean."""
        mean = [0.5, 0.3]
        inv_cov = invert_2x2_spd(0.01, 0.0, 0.01)
        impersonator = [0.8, 0.1]
        d = mahalanobis_distance_2d(impersonator, mean, inv_cov)
        assert d > 3.0  # Outside 3σ → substitution detected

    def test_kl_divergence_genuine(self):
        """Same softmax distribution → KL ≈ 0."""
        logits = [2.0, 1.0, 0.5, 0.1]
        p = softmax(logits)
        kl = kl_divergence(p, p)
        assert abs(kl) < 1e-10

    def test_kl_divergence_different(self):
        """Different distributions → KL > 0."""
        p = softmax([2.0, 1.0, 0.5, 0.1])
        q = softmax([0.1, 0.5, 1.0, 2.0])
        kl = kl_divergence(p, q)
        assert kl > 0.0

    def test_symmetric_kl_symmetric(self):
        """D_sym(P, Q) = D_sym(Q, P)."""
        p = softmax([2.0, 1.0, 0.5])
        q = softmax([0.5, 1.0, 2.0])
        assert abs(symmetric_kl(p, q) - symmetric_kl(q, p)) < 1e-10
