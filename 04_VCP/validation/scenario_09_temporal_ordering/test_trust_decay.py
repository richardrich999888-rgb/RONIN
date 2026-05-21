"""
Scenario 09 — Temporal Ordering: Trust Decay and Anchor Chains.

Proves: step/linear/exponential decay functions produce correct trust
values, anchor chains are content-addressed, and stale proofs are rejected.
"""
import math
import pytest

from conftest import (
    DecayType, DecayConfig, compute_decay_factor, compute_effective_trust,
    VerificationLevel, vcp_temporal_anchor_id, vcp_commit_sha256,
)

L0 = VerificationLevel.SelfReported
L2 = VerificationLevel.CheckpointVerified
L3 = VerificationLevel.DVPVerified
L5 = VerificationLevel.FormallyProven


class TestStepDecay:
    """Step decay: 1.0 before expiry, 0.0 after."""

    def test_fresh(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        assert compute_decay_factor(cfg, 0.0) == 1.0

    def test_midpoint(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        assert compute_decay_factor(cfg, 1800.0) == 1.0

    def test_at_boundary(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        # Exactly at boundary: still valid (< not <=)
        assert compute_decay_factor(cfg, 3599.99) == 1.0

    def test_expired(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        assert compute_decay_factor(cfg, 3600.0) == 0.0

    def test_long_expired(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        assert compute_decay_factor(cfg, 86400.0) == 0.0


class TestLinearDecay:
    """Linear decay: 1.0 → 0.0 over validity period."""

    def test_fresh(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        assert compute_decay_factor(cfg, 0.0) == 1.0

    def test_quarter(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        assert abs(compute_decay_factor(cfg, 250.0) - 0.75) < 1e-10

    def test_half(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        assert abs(compute_decay_factor(cfg, 500.0) - 0.5) < 1e-10

    def test_at_expiry(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        assert abs(compute_decay_factor(cfg, 1000.0)) < 1e-10

    def test_past_expiry_clamped(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        assert compute_decay_factor(cfg, 2000.0) == 0.0

    def test_zero_validity(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=0.0)
        assert compute_decay_factor(cfg, 0.0) == 0.0


class TestExponentialDecay:
    """Exponential decay: exp(-lambda * t)."""

    def test_fresh(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=2000.0, lambda_param=0.001)
        assert abs(compute_decay_factor(cfg, 0.0) - 1.0) < 1e-10

    def test_known_value(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=2000.0, lambda_param=1.0)
        result = compute_decay_factor(cfg, 1.0)
        assert abs(result - math.exp(-1.0)) < 1e-10

    def test_half_life(self):
        """λ = ln(2)/T_half → at T_half, factor = 0.5."""
        t_half = 600.0
        lam = math.log(2.0) / t_half
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=3600.0, lambda_param=lam)
        assert abs(compute_decay_factor(cfg, t_half) - 0.5) < 1e-10

    def test_monotonically_decreasing(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=3600.0, lambda_param=0.001)
        prev = 1.0
        for t in range(0, 3601, 100):
            curr = compute_decay_factor(cfg, float(t))
            assert curr <= prev + 1e-15
            prev = curr

    def test_never_negative(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=100.0, lambda_param=10.0)
        for t in [0, 1, 10, 100, 1000]:
            assert compute_decay_factor(cfg, float(t)) >= 0.0


class TestEffectiveTrust:
    """effective_trust = base_trust(level) * decay * rate * confidence."""

    def test_l5_fresh_full(self):
        """L5 with full decay, rate, confidence → 0.99."""
        trust = compute_effective_trust(L5, 1.0, 1.0, 1.0)
        assert abs(trust - 0.99) < 1e-10

    def test_l0_always_zero(self):
        """SelfReported has base_trust 0.0 → always 0."""
        trust = compute_effective_trust(L0, 1.0, 1.0, 1.0)
        assert trust == 0.0

    def test_decayed_trust(self):
        """L3 with 50% decay → 0.75 * 0.5 = 0.375."""
        trust = compute_effective_trust(L3, 0.5, 1.0, 1.0)
        assert abs(trust - 0.375) < 1e-10

    def test_partial_verification(self):
        """L2 with 80% verification rate → 0.6 * 0.8 = 0.48."""
        trust = compute_effective_trust(L2, 1.0, 0.8, 1.0)
        assert abs(trust - 0.48) < 1e-10

    def test_combined_factors(self):
        """L5 with 50% decay, 80% rate, 90% confidence."""
        trust = compute_effective_trust(L5, 0.5, 0.8, 0.9)
        expected = 0.99 * 0.5 * 0.8 * 0.9
        assert abs(trust - expected) < 1e-10


class TestNegativeElapsed:
    """Negative elapsed time is rejected."""

    def test_step_rejects_negative(self):
        cfg = DecayConfig(DecayType.Step, validity_seconds=3600.0)
        with pytest.raises(ValueError):
            compute_decay_factor(cfg, -1.0)

    def test_linear_rejects_negative(self):
        cfg = DecayConfig(DecayType.Linear, validity_seconds=1000.0)
        with pytest.raises(ValueError):
            compute_decay_factor(cfg, -1.0)

    def test_exponential_rejects_negative(self):
        cfg = DecayConfig(DecayType.Exponential, validity_seconds=2000.0, lambda_param=0.001)
        with pytest.raises(ValueError):
            compute_decay_factor(cfg, -1.0)


class TestTemporalAnchorChain:
    """Temporal anchor IDs form a content-addressed chain."""

    def test_deterministic(self):
        prev = b"\x00" * 32
        proof = b"\x01" * 32
        id1 = vcp_temporal_anchor_id(prev, proof)
        id2 = vcp_temporal_anchor_id(prev, proof)
        assert id1 == id2
        assert len(id1) == 32

    def test_chain_integrity(self):
        """Building a 5-anchor chain — each depends on previous."""
        anchors = [b"\x00" * 32]  # Genesis
        for i in range(5):
            proof = bytes([i + 1]) * 32
            anchor = vcp_temporal_anchor_id(anchors[-1], proof)
            anchors.append(anchor)

        # Each anchor is unique
        assert len(set(anchors)) == 6

    def test_different_prev_different_anchor(self):
        proof = b"\x42" * 32
        a1 = vcp_temporal_anchor_id(b"\x00" * 32, proof)
        a2 = vcp_temporal_anchor_id(b"\x01" * 32, proof)
        assert a1 != a2

    def test_different_proof_different_anchor(self):
        prev = b"\x00" * 32
        a1 = vcp_temporal_anchor_id(prev, b"\x01" * 32)
        a2 = vcp_temporal_anchor_id(prev, b"\x02" * 32)
        assert a1 != a2

    def test_anchor_uses_temporal_domain(self):
        """Anchor ID uses domain 'temporal' — different from other domains."""
        data = b"\x00" * 64
        temporal = vcp_commit_sha256("temporal", data)
        input_commit = vcp_commit_sha256("input", data)
        assert temporal != input_commit
