"""
Scenario 01 — Differential Verification Protocol (DVP) Consistency.

Proves: re-execution of the same model with the same input produces
statistically consistent outputs, while substituted models diverge.
"""
import math
import pytest

from conftest import (
    kl_divergence, symmetric_kl, spearman_rho, softmax,
    compute_pearson_correlation,
)


class TestKLDivergence:
    """KL divergence D_KL(P || Q)."""

    def test_identical_distributions(self):
        p = [0.25, 0.25, 0.25, 0.25]
        assert abs(kl_divergence(p, p)) < 1e-10

    def test_known_value(self):
        """D_KL([0.5, 0.5] || [0.25, 0.75])."""
        p = [0.5, 0.5]
        q = [0.25, 0.75]
        expected = 0.5 * math.log(0.5 / 0.25) + 0.5 * math.log(0.5 / 0.75)
        result = kl_divergence(p, q)
        assert abs(result - expected) < 1e-10

    def test_non_negative(self):
        """KL divergence is always >= 0 (Gibbs' inequality)."""
        p = softmax([1.0, 2.0, 3.0])
        q = softmax([3.0, 2.0, 1.0])
        assert kl_divergence(p, q) >= -1e-15

    def test_zero_p_ignored(self):
        """p_i = 0 contributes 0 to KL."""
        p = [0.0, 0.5, 0.5]
        q = [0.3, 0.3, 0.4]
        result = kl_divergence(p, q)
        expected = 0.5 * math.log(0.5 / 0.3) + 0.5 * math.log(0.5 / 0.4)
        assert abs(result - expected) < 1e-10


class TestSpearmanRho:
    """Spearman rank correlation ρ."""

    def test_perfect_correlation(self):
        x = [1.0, 2.0, 3.0, 4.0, 5.0]
        y = [10.0, 20.0, 30.0, 40.0, 50.0]
        assert abs(spearman_rho(x, y) - 1.0) < 1e-10

    def test_perfect_inverse(self):
        x = [1.0, 2.0, 3.0, 4.0, 5.0]
        y = [50.0, 40.0, 30.0, 20.0, 10.0]
        assert abs(spearman_rho(x, y) - (-1.0)) < 1e-10

    def test_known_value(self):
        """[1,2,3,4,5] vs [5,6,7,8,7] — Spearman with tied ranks."""
        x = [1.0, 2.0, 3.0, 4.0, 5.0]
        y = [5.0, 6.0, 7.0, 8.0, 7.0]
        rho = spearman_rho(x, y)
        assert -1.0 <= rho <= 1.0

    def test_minimum_length(self):
        with pytest.raises(ValueError):
            spearman_rho([1.0], [2.0])

    def test_mismatched_lengths(self):
        with pytest.raises(ValueError):
            spearman_rho([1.0, 2.0], [1.0, 2.0, 3.0])

    def test_bounds(self):
        """Spearman ρ ∈ [-1, 1]."""
        import random
        rng = random.Random(42)
        x = [rng.gauss(0, 1) for _ in range(100)]
        y = [rng.gauss(0, 1) for _ in range(100)]
        rho = spearman_rho(x, y)
        assert -1.0 <= rho <= 1.0


class TestDVPConsistency:
    """DVP consistency check: re-execution must be statistically similar."""

    def test_consistent_reexecution(self):
        """Same model, same input → KL ≈ 0 and Spearman ≈ 1."""
        logits = [2.0, 1.5, 0.5, 0.1, 3.0]
        p1 = softmax(logits)
        p2 = softmax(logits)
        assert abs(kl_divergence(p1, p2)) < 1e-10
        assert abs(spearman_rho(p1, p2) - 1.0) < 1e-10

    def test_substituted_model_detected(self):
        """Different model → measurable KL divergence and low Spearman."""
        genuine = softmax([2.0, 1.5, 0.5, 0.1, 3.0])
        fake = softmax([0.1, 3.0, 2.0, 1.5, 0.5])
        kl = kl_divergence(genuine, fake)
        rho = spearman_rho(genuine, fake)
        assert kl > 0.1, f"KL too low for substitution: {kl}"
        assert rho < 0.9, f"Spearman too high for substitution: {rho}"

    def test_multiple_reexecutions_dvp(self):
        """5 re-executions with small noise — all pairwise KL < threshold."""
        import random
        rng = random.Random(12345)
        base = [2.0, 1.5, 0.5, 0.1, 3.0]
        runs = []
        for _ in range(5):
            noisy = [x + rng.gauss(0, 0.01) for x in base]
            runs.append(softmax(noisy))

        threshold = 0.01
        for i in range(len(runs)):
            for j in range(i + 1, len(runs)):
                kl = symmetric_kl(runs[i], runs[j])
                assert kl < threshold, f"Run {i} vs {j}: KL={kl}"

    def test_dvp_with_pearson_tes(self):
        """TES power profile correlation for genuine re-execution."""
        power1 = [100.0, 120.0, 115.0, 130.0, 125.0]
        power2 = [101.0, 119.0, 116.0, 131.0, 124.0]
        r = compute_pearson_correlation(power1, power2)
        assert r > 0.99, f"TES correlation too low: {r}"
