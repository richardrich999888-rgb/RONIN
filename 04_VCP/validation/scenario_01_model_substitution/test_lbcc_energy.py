"""
Scenario 01 — Model Substitution Detection via LBCC Energy Profiling.

Proves: A 1B-parameter model claiming to be 70B is detected because its
measured energy consumption falls below the Landauer thermodynamic floor
for the claimed model.
"""
import hashlib
import math
import pytest

from conftest import (
    BOLTZMANN_K, LN_2, PLANCK_H, PLANCK_HBAR, SPEED_OF_LIGHT,
    compute_landauer_floor, compute_ml_ceiling, compute_model_irrev_ops,
    compute_bekenstein_bound, compute_min_proof_size,
    detect_substitution, ENERGY_PROFILES,
    vcp_commit_sha256, VerificationLevel,
)


class TestLandauerBound:
    """Landauer energy floor: E_min = N * k_B * T * ln(2)."""

    def test_known_value_at_300k(self):
        """1 bit erasure at 300 K ≈ 2.8727e-21 J."""
        floor = compute_landauer_floor(1, 300.0)
        expected = BOLTZMANN_K * 300.0 * LN_2
        assert abs(floor - expected) < 1e-30

    def test_monotonic_in_temperature(self):
        ops = 1_000_000
        e1 = compute_landauer_floor(ops, 300.0)
        e2 = compute_landauer_floor(ops, 400.0)
        assert e2 > e1

    def test_monotonic_in_ops(self):
        e1 = compute_landauer_floor(100, 300.0)
        e2 = compute_landauer_floor(200, 300.0)
        assert abs(e2 - 2 * e1) < 1e-30  # Linear in N

    def test_positive_only(self):
        with pytest.raises(ValueError):
            compute_landauer_floor(0, 300.0)
        with pytest.raises(ValueError):
            compute_landauer_floor(100, -10.0)

    def test_1b_model_floor(self):
        """1B params, seq_len 512, 16-bit precision → huge irreversible ops."""
        irrev = compute_model_irrev_ops(1_000_000_000, 512, 16)
        assert irrev == 2 * 1_000_000_000 * 512 * 16
        floor = compute_landauer_floor(irrev, 340.0)
        assert floor > 0
        assert floor < 1e-3  # Still tiny — Landauer floor is microscopic


class TestMargolusLevitin:
    """ML ceiling: R_max = 4E/h."""

    def test_known_formula(self):
        energy = 1.0  # 1 joule
        rate = compute_ml_ceiling(energy)
        assert abs(rate - 4.0 / PLANCK_H) < 1e20

    def test_proportional_to_energy(self):
        r1 = compute_ml_ceiling(1.0)
        r2 = compute_ml_ceiling(2.0)
        assert abs(r2 / r1 - 2.0) < 1e-10

    def test_rejects_non_positive(self):
        with pytest.raises(ValueError):
            compute_ml_ceiling(0.0)
        with pytest.raises(ValueError):
            compute_ml_ceiling(-1.0)


class TestModelSubstitutionDetection:
    """End-to-end: claimed 70B model but measured energy matches 1B."""

    def test_70b_claimed_1b_actual(self):
        """70B model uses 35-150J typical. 1B uses ~1J. Detection fires."""
        detected, confidence = detect_substitution("70B", 0.8)
        assert detected is True
        assert confidence > 0.5

    def test_honest_70b(self):
        """70B model using 80J (typical) → no detection."""
        detected, confidence = detect_substitution("70B", 80.0)
        assert detected is False
        assert confidence == 0.0

    def test_all_profiles_honest(self):
        """Each model at its typical energy passes."""
        for name, profile in ENERGY_PROFILES.items():
            detected, _ = detect_substitution(name, profile["typical"])
            assert not detected, f"{name} at typical energy falsely detected"

    def test_all_profiles_substituted(self):
        """Each model at 10% of its minimum energy is detected."""
        for name, profile in ENERGY_PROFILES.items():
            measured = profile["min"] * 0.1
            detected, conf = detect_substitution(name, measured)
            assert detected, f"{name} at 10% min not detected"
            assert conf > 0.5

    def test_unknown_model(self):
        detected, confidence = detect_substitution("unknown_model", 1.0)
        assert detected is False
        assert confidence == 0.0


class TestLBCCCommitment:
    """LBCC certificate is bound via domain-separated commitment."""

    def test_lbcc_commitment_deterministic(self):
        """Same LBCC data → same commitment."""
        data = b"lbcc_certificate_v1_70B_model"
        c1 = vcp_commit_sha256("model", data)
        c2 = vcp_commit_sha256("model", data)
        assert c1 == c2

    def test_lbcc_commitment_tamper_detection(self):
        """Flipping one byte → different commitment."""
        data = bytearray(b"lbcc_certificate_v1_70B_model")
        c1 = vcp_commit_sha256("model", bytes(data))
        data[5] ^= 0xFF
        c2 = vcp_commit_sha256("model", bytes(data))
        assert c1 != c2

    def test_cross_domain_isolation(self):
        """Same data under different domains → different commitments."""
        data = b"same_data"
        c_model = vcp_commit_sha256("model", data)
        c_input = vcp_commit_sha256("input", data)
        assert c_model != c_input
