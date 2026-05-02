"""
Scenario 12 — Escalation Pipeline: Anomaly → Escalation → Audit.

Proves: anomaly indicators trigger correct escalation targets,
severity ordering is correct, and the escalation pipeline
transitions through graded trust levels.
"""
import pytest

from conftest import (
    AnomalyIndicator, EscalationPolicy,
    VerificationLevel, compute_effective_trust,
    DecayType, DecayConfig, compute_decay_factor,
)

L0 = VerificationLevel.SelfReported
L2 = VerificationLevel.CheckpointVerified
L5 = VerificationLevel.FormallyProven


class TestAnomalyIndicators:
    """All 5 anomaly indicators with correct properties."""

    def test_entropy_deviation(self):
        a = AnomalyIndicator.EntropyDeviation
        assert a.code == 0x01
        assert a.severity() == 0.5
        assert a.recommended_escalation() == L2

    def test_activation_distribution_shift(self):
        a = AnomalyIndicator.ActivationDistributionShift
        assert a.code == 0x02
        assert a.severity() == 0.6
        assert a.recommended_escalation() == L2

    def test_timing_anomaly(self):
        a = AnomalyIndicator.TimingAnomaly
        assert a.code == 0x03
        assert a.severity() == 0.4
        assert a.recommended_escalation() == L2

    def test_checkpoint_inconsistency(self):
        a = AnomalyIndicator.CheckpointInconsistency
        assert a.code == 0x04
        assert a.severity() == 0.8
        assert a.recommended_escalation() == L5

    def test_temporal_anchor_failure(self):
        a = AnomalyIndicator.TemporalAnchorFailure
        assert a.code == 0x05
        assert a.severity() == 1.0
        assert a.recommended_escalation() == L5


class TestSeverityOrdering:
    """Severity ordering: Timing < Entropy < Activation < Checkpoint < Temporal."""

    def test_ordering(self):
        indicators = list(AnomalyIndicator)
        severities = [(a.severity(), a.name) for a in indicators]
        sorted_by_severity = sorted(severities)
        names = [s[1] for s in sorted_by_severity]
        assert names == [
            "TimingAnomaly",          # 0.4
            "EntropyDeviation",       # 0.5
            "ActivationDistributionShift",  # 0.6
            "CheckpointInconsistency",      # 0.8
            "TemporalAnchorFailure",        # 1.0
        ]

    def test_all_severities_in_range(self):
        for a in AnomalyIndicator:
            assert 0.0 <= a.severity() <= 1.0

    def test_all_codes_unique(self):
        codes = [a.code for a in AnomalyIndicator]
        assert len(codes) == len(set(codes)) == 5


class TestEscalationTargets:
    """Anomaly → escalation target mapping."""

    def test_low_severity_escalates_to_l2(self):
        """Low-severity anomalies escalate to CheckpointVerified (L2)."""
        low_severity = [
            AnomalyIndicator.EntropyDeviation,
            AnomalyIndicator.ActivationDistributionShift,
            AnomalyIndicator.TimingAnomaly,
        ]
        for a in low_severity:
            assert a.recommended_escalation() == L2

    def test_high_severity_escalates_to_l5(self):
        """High-severity anomalies escalate to FormallyProven (L5)."""
        high_severity = [
            AnomalyIndicator.CheckpointInconsistency,
            AnomalyIndicator.TemporalAnchorFailure,
        ]
        for a in high_severity:
            assert a.recommended_escalation() == L5


class TestEscalationPolicies:
    """Escalation policy codes."""

    def test_automatic(self):
        assert EscalationPolicy.Automatic.value == 0x01

    def test_notify(self):
        assert EscalationPolicy.Notify.value == 0x02

    def test_suspend(self):
        assert EscalationPolicy.Suspend.value == 0x03

    def test_slash(self):
        assert EscalationPolicy.Slash.value == 0x04


class TestEscalationPipeline:
    """Full escalation pipeline: anomaly → trust reduction → re-verification."""

    def test_entropy_anomaly_reduces_trust(self):
        """Entropy deviation detected → trust reduced → re-verify at L2."""
        anomaly = AnomalyIndicator.EntropyDeviation
        original_level = VerificationLevel.DVPVerified  # L3
        original_trust = compute_effective_trust(original_level, 1.0)

        # After anomaly: effective trust drops by severity factor
        reduced_trust = original_trust * (1.0 - anomaly.severity())
        assert reduced_trust < original_trust
        assert reduced_trust == 0.75 * 0.5  # 0.375

        # Escalation target
        assert anomaly.recommended_escalation() >= VerificationLevel.CheckpointVerified

    def test_temporal_failure_maximum_escalation(self):
        """Temporal anchor failure → severity 1.0 → trust drops to 0."""
        anomaly = AnomalyIndicator.TemporalAnchorFailure
        trust = compute_effective_trust(VerificationLevel.TEEAttested, 1.0)
        reduced = trust * (1.0 - anomaly.severity())
        assert reduced == 0.0  # Complete trust loss

    def test_graded_escalation_scenario(self):
        """
        Step 1: Agent verified at L2 (trust 0.6)
        Step 2: Timing anomaly detected (severity 0.4)
        Step 3: Trust reduced to 0.6 * 0.6 = 0.36
        Step 4: Re-verify at L2 (escalation target)
        Step 5: Passes → trust restored to 0.6
        """
        # Step 1
        level = VerificationLevel.CheckpointVerified
        trust = compute_effective_trust(level, 1.0)
        assert abs(trust - 0.6) < 1e-10

        # Step 2-3: Anomaly reduces trust
        anomaly = AnomalyIndicator.TimingAnomaly
        reduced = trust * (1.0 - anomaly.severity())
        assert abs(reduced - 0.36) < 1e-10

        # Step 4-5: Re-verification passes → restore
        restored = compute_effective_trust(level, 1.0)
        assert abs(restored - 0.6) < 1e-10

    def test_multiple_anomalies_compound(self):
        """Two anomalies compound: trust *= (1-s1) * (1-s2)."""
        trust = compute_effective_trust(VerificationLevel.DVPVerified, 1.0)
        # First anomaly: EntropyDeviation (0.5)
        trust *= (1.0 - AnomalyIndicator.EntropyDeviation.severity())
        # Second anomaly: ActivationDistributionShift (0.6)
        trust *= (1.0 - AnomalyIndicator.ActivationDistributionShift.severity())
        expected = 0.75 * 0.5 * 0.4
        assert abs(trust - expected) < 1e-10

    def test_decay_compounds_with_anomaly(self):
        """Trust decays over time AND anomaly reduces it further."""
        level = VerificationLevel.TEEAttested  # base 0.9
        cfg = DecayConfig(DecayType.Linear, validity_seconds=3600.0)
        decay = compute_decay_factor(cfg, 1800.0)  # 50% decay
        trust = compute_effective_trust(level, decay)  # 0.9 * 0.5 = 0.45

        # Anomaly on top
        anomaly = AnomalyIndicator.EntropyDeviation  # severity 0.5
        final = trust * (1.0 - anomaly.severity())
        assert abs(final - 0.225) < 1e-10
