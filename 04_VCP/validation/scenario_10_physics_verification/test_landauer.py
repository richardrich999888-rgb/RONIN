"""
Scenario 10 — Physics Layer 1: Landauer Bound.

Proves: E_min = N * k_B * T * ln(2) is computed correctly and
measured energy >= Landauer floor for valid computations.
"""
import pytest

from conftest import (
    BOLTZMANN_K, LN_2,
    compute_landauer_floor, compute_model_irrev_ops,
)


class TestLandauerFloor:
    """Landauer energy floor computation."""

    def test_single_op_300k(self):
        expected = BOLTZMANN_K * 300.0 * LN_2
        assert abs(compute_landauer_floor(1, 300.0) - expected) < 1e-30

    def test_million_ops_300k(self):
        expected = 1_000_000 * BOLTZMANN_K * 300.0 * LN_2
        assert abs(compute_landauer_floor(1_000_000, 300.0) - expected) < 1e-18

    def test_linear_in_ops(self):
        e1 = compute_landauer_floor(100, 300.0)
        e10 = compute_landauer_floor(1000, 300.0)
        assert abs(e10 / e1 - 10.0) < 1e-10

    def test_linear_in_temperature(self):
        e300 = compute_landauer_floor(1000, 300.0)
        e600 = compute_landauer_floor(1000, 600.0)
        assert abs(e600 / e300 - 2.0) < 1e-10

    def test_positive_only(self):
        with pytest.raises(ValueError):
            compute_landauer_floor(0, 300.0)
        with pytest.raises(ValueError):
            compute_landauer_floor(100, 0.0)
        with pytest.raises(ValueError):
            compute_landauer_floor(100, -273.0)


class TestIrreversibleOps:
    """Irreversible bit operations for transformer inference."""

    def test_1b_model(self):
        irrev = compute_model_irrev_ops(1_000_000_000, 512, 16)
        assert irrev == 2 * 1_000_000_000 * 512 * 16

    def test_7b_model(self):
        irrev = compute_model_irrev_ops(7_000_000_000, 2048, 16)
        assert irrev == 2 * 7_000_000_000 * 2048 * 16

    def test_zero_params(self):
        assert compute_model_irrev_ops(0, 512, 16) == 0

    def test_proportional_to_params(self):
        irrev1 = compute_model_irrev_ops(1_000_000, 512, 16)
        irrev2 = compute_model_irrev_ops(2_000_000, 512, 16)
        assert irrev2 == 2 * irrev1


class TestLandauerModelVerification:
    """End-to-end: model energy vs Landauer floor."""

    def test_70b_model_passes(self):
        """70B model at 80J measured easily exceeds Landauer floor."""
        irrev = compute_model_irrev_ops(70_000_000_000, 2048, 16)
        floor = compute_landauer_floor(irrev, 340.0)
        measured = 80.0  # joules
        assert measured > floor
        ratio = measured / floor
        assert ratio > 1e5  # Large headroom — real energy far exceeds thermodynamic floor

    def test_fabricated_claim_detected(self):
        """Claiming 10^30 ops but only 1J measured → ratio < 1."""
        irrev = 10**30
        floor = compute_landauer_floor(irrev, 340.0)
        measured = 1.0
        assert measured < floor  # Thermodynamically impossible
