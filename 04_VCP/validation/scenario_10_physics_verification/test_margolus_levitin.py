"""
Scenario 10 — Physics Layer 2: Margolus-Levitin Ceiling.

Proves: R_max = 4E/h gives the absolute maximum computation rate,
and claimed rates exceeding this are rejected.
"""
import pytest

from conftest import PLANCK_H, compute_ml_ceiling, compute_landauer_floor


class TestMLCeiling:
    """Margolus-Levitin computation rate ceiling."""

    def test_one_joule(self):
        """1 J → 4/h ≈ 6.04e33 ops/s."""
        rate = compute_ml_ceiling(1.0)
        expected = 4.0 / PLANCK_H
        assert abs(rate - expected) < 1e20

    def test_proportional_to_energy(self):
        r1 = compute_ml_ceiling(1.0)
        r2 = compute_ml_ceiling(2.0)
        assert abs(r2 / r1 - 2.0) < 1e-10

    def test_micro_joule(self):
        """1 μJ → still enormous rate."""
        rate = compute_ml_ceiling(1e-6)
        assert rate > 1e27

    def test_rejects_non_positive(self):
        with pytest.raises(ValueError):
            compute_ml_ceiling(0.0)
        with pytest.raises(ValueError):
            compute_ml_ceiling(-1.0)


class TestTwoSidedBound:
    """Landauer floor + ML ceiling constrains valid computations."""

    def test_valid_range(self):
        """For realistic GPU: measured energy in [Landauer floor, ∞) and
        claimed rate in [0, ML ceiling]."""
        irrev_ops = 10**15
        temperature = 340.0
        measured_energy = 10.0  # 10 joules
        claimed_rate = 10**12  # 1 THz

        floor = compute_landauer_floor(irrev_ops, temperature)
        ceiling = compute_ml_ceiling(measured_energy)

        assert measured_energy >= floor
        assert claimed_rate <= ceiling

    def test_impossible_rate_rejected(self):
        """Claiming 10^40 ops/s with 1J of energy violates ML."""
        ceiling = compute_ml_ceiling(1.0)
        claimed = 1e40
        assert claimed > ceiling  # Impossible
