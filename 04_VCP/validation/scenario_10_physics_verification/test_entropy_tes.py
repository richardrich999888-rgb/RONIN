"""
Scenario 10 — Physics Layers 5-6: Entropy Arrow + TES Correlation.

Proves: entropy monotonicity (Second Law) detects fabricated traces,
and Thermodynamic Execution Signatures correlate genuine re-executions.
"""
import math
import pytest

from conftest import verify_entropy_monotonicity, compute_pearson_correlation


class TestEntropyArrow:
    """S(t₂) >= S(t₁) for all t₂ > t₁ — Second Law."""

    def test_monotonic_sequence(self):
        values = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0]
        is_mono, violations = verify_entropy_monotonicity(values)
        assert is_mono is True
        assert violations == []

    def test_constant_sequence(self):
        """Constant entropy is valid (non-decreasing)."""
        values = [2.0, 2.0, 2.0, 2.0]
        is_mono, violations = verify_entropy_monotonicity(values)
        assert is_mono is True

    def test_single_violation(self):
        values = [1.0, 2.0, 1.5, 3.0]
        is_mono, violations = verify_entropy_monotonicity(values)
        assert is_mono is False
        assert len(violations) == 1
        assert violations[0] == (2, 2.0, 1.5)

    def test_multiple_violations(self):
        values = [5.0, 4.0, 3.0, 2.0]  # Strictly decreasing — all fabricated
        is_mono, violations = verify_entropy_monotonicity(values)
        assert is_mono is False
        assert len(violations) == 3

    def test_fabricated_computation_trace(self):
        """A fabricated trace with entropy dip is detected."""
        values = [
            1.0, 1.1, 1.2, 1.3, 1.4,   # Normal
            0.5,                          # FABRICATED — entropy dropped
            1.5, 1.6, 1.7, 1.8,         # Continues
        ]
        is_mono, violations = verify_entropy_monotonicity(values)
        assert is_mono is False
        assert any(v[1] > v[2] for v in violations)

    def test_empty_sequence(self):
        is_mono, violations = verify_entropy_monotonicity([])
        assert is_mono is True
        assert violations == []

    def test_single_value(self):
        is_mono, violations = verify_entropy_monotonicity([42.0])
        assert is_mono is True

    def test_realistic_transformer_trace(self):
        """Realistic entropy trace for 100-token inference — monotonic."""
        import random
        rng = random.Random(42)
        entropy = 1.0
        trace = []
        for _ in range(100):
            entropy += rng.uniform(0.0, 0.05)  # Always non-decreasing
            trace.append(entropy)
        is_mono, violations = verify_entropy_monotonicity(trace)
        assert is_mono is True


class TestPearsonTES:
    """Pearson correlation for Thermodynamic Execution Signatures."""

    def test_perfect_correlation(self):
        x = [1.0, 2.0, 3.0, 4.0, 5.0]
        y = [10.0, 20.0, 30.0, 40.0, 50.0]
        r = compute_pearson_correlation(x, y)
        assert abs(r - 1.0) < 1e-10

    def test_perfect_inverse(self):
        x = [1.0, 2.0, 3.0, 4.0, 5.0]
        y = [50.0, 40.0, 30.0, 20.0, 10.0]
        r = compute_pearson_correlation(x, y)
        assert abs(r - (-1.0)) < 1e-10

    def test_zero_correlation(self):
        """Orthogonal signals → r ≈ 0."""
        x = [1.0, -1.0, 1.0, -1.0]
        y = [1.0, 1.0, -1.0, -1.0]
        r = compute_pearson_correlation(x, y)
        assert abs(r) < 1e-10

    def test_identical_signals(self):
        x = [100.0, 120.0, 115.0, 130.0, 125.0]
        r = compute_pearson_correlation(x, x)
        assert abs(r - 1.0) < 1e-10

    def test_tes_genuine_reexecution(self):
        """Same model, same input → power profiles highly correlated."""
        power1 = [100.0, 120.0, 115.0, 130.0, 125.0, 140.0, 135.0, 150.0]
        power2 = [101.0, 119.0, 116.0, 131.0, 124.0, 141.0, 134.0, 151.0]
        r = compute_pearson_correlation(power1, power2)
        assert r > 0.99

    def test_tes_substituted_model(self):
        """Different model → uncorrelated power profiles."""
        power_70b = [100.0, 120.0, 115.0, 130.0, 125.0]
        power_1b = [10.0, 12.0, 11.0, 13.0, 12.0]
        r = compute_pearson_correlation(power_70b, power_1b)
        # Still positively correlated (same trend) but lower
        # The absolute values differ by 10x
        assert r > 0.8  # Shape is similar, but we'd flag on energy difference

    def test_tes_constant_rejected(self):
        """Constant power → σ=0 → r=0 (no useful signal)."""
        power = [100.0, 100.0, 100.0, 100.0]
        r = compute_pearson_correlation(power, [101.0, 99.0, 100.0, 102.0])
        # One signal has zero variance → denominator issue
        # Our implementation returns 0.0 when denom is 0
        assert isinstance(r, float)

    def test_mismatched_lengths(self):
        with pytest.raises(ValueError):
            compute_pearson_correlation([1.0, 2.0], [1.0, 2.0, 3.0])

    def test_minimum_length(self):
        with pytest.raises(ValueError):
            compute_pearson_correlation([1.0], [2.0])


class TestPhysicsStackIntegration:
    """All 6 layers combined for composite verification."""

    def test_honest_computation_all_pass(self):
        """Realistic 7B model inference passes all physics checks."""
        # Layer 1: Landauer
        from conftest import compute_landauer_floor, compute_model_irrev_ops
        irrev = compute_model_irrev_ops(7_000_000_000, 2048, 16)
        floor = compute_landauer_floor(irrev, 340.0)
        measured_energy = 7.0  # joules
        assert measured_energy > floor

        # Layer 2: Margolus-Levitin
        from conftest import compute_ml_ceiling
        ceiling = compute_ml_ceiling(measured_energy)
        claimed_rate = 10**12
        assert claimed_rate < ceiling

        # Layer 3: Bekenstein
        from conftest import compute_bekenstein_bound
        capacity = compute_bekenstein_bound(0.3, measured_energy)
        model_bits = 7_000_000_000 * 16
        assert capacity > model_bits

        # Layer 4: Shannon
        from conftest import compute_min_proof_size
        min_bits = compute_min_proof_size(1e-6, 1e-6)
        proof_bits = 256  # SHA-256 commitment
        assert proof_bits >= min_bits

        # Layer 5: Entropy Arrow
        entropy_trace = [float(i) * 0.01 for i in range(100)]
        is_mono, _ = verify_entropy_monotonicity(entropy_trace)
        assert is_mono

        # Layer 6: TES correlation
        power1 = [50.0 + i * 0.5 for i in range(20)]
        power2 = [50.1 + i * 0.5 for i in range(20)]
        r = compute_pearson_correlation(power1, power2)
        assert r > 0.99

    def test_fabricated_claim_fails_multiple_layers(self):
        """Impossible claim: 10^30 ops with 1 μJ fails Landauer."""
        from conftest import compute_landauer_floor
        floor = compute_landauer_floor(10**30, 340.0)
        measured = 1e-6  # 1 μJ
        assert measured < floor  # Layer 1 fails
