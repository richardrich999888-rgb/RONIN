"""
Scenario 02 — EU AI Act Compliance: Article 12 Audit Trail.

Proves: audit records are content-addressed, compliance frameworks
enforce correct retention policies, and regulatory queries work.
"""
import hashlib
import struct
import time
import pytest

from conftest import (
    vcp_audit_record_id, ComplianceFramework, strictest_retention,
    VerificationLevel,
)


class TestAuditRecordID:
    """Content-addressed audit record IDs."""

    def test_deterministic(self, sample_agent_id, sample_execution_id):
        ts = 1_700_000_000_000_000_000  # ~2023 in nanoseconds
        id1 = vcp_audit_record_id(ts, sample_agent_id, sample_execution_id)
        id2 = vcp_audit_record_id(ts, sample_agent_id, sample_execution_id)
        assert id1 == id2
        assert len(id1) == 32

    def test_different_timestamps(self, sample_agent_id, sample_execution_id):
        id1 = vcp_audit_record_id(1000, sample_agent_id, sample_execution_id)
        id2 = vcp_audit_record_id(2000, sample_agent_id, sample_execution_id)
        assert id1 != id2

    def test_different_agents(self, sample_execution_id):
        agent_a = hashlib.sha256(b"agent_a").digest()
        agent_b = hashlib.sha256(b"agent_b").digest()
        ts = 1000
        id1 = vcp_audit_record_id(ts, agent_a, sample_execution_id)
        id2 = vcp_audit_record_id(ts, agent_b, sample_execution_id)
        assert id1 != id2

    def test_different_executions(self, sample_agent_id):
        exec_a = hashlib.sha256(b"exec_a").digest()
        exec_b = hashlib.sha256(b"exec_b").digest()
        ts = 1000
        id1 = vcp_audit_record_id(ts, sample_agent_id, exec_a)
        id2 = vcp_audit_record_id(ts, sample_agent_id, exec_b)
        assert id1 != id2

    def test_nonzero(self, sample_agent_id, sample_execution_id):
        record_id = vcp_audit_record_id(0, sample_agent_id, sample_execution_id)
        assert record_id != b"\x00" * 32

    def test_rejects_wrong_length(self):
        with pytest.raises(ValueError):
            vcp_audit_record_id(0, b"\x00" * 31, b"\x00" * 32)
        with pytest.raises(ValueError):
            vcp_audit_record_id(0, b"\x00" * 32, b"\x00" * 33)

    def test_uses_le_timestamp(self, sample_agent_id, sample_execution_id):
        """Verify the record ID uses little-endian timestamp encoding."""
        ts = 0x0102030405060708
        record_id = vcp_audit_record_id(ts, sample_agent_id, sample_execution_id)
        # Manually compute expected
        payload = (
            b"VCP-AUDIT/"
            + struct.pack("<Q", ts)
            + sample_agent_id
            + sample_execution_id
        )
        expected = hashlib.sha256(payload).digest()
        assert record_id == expected


class TestEUAIActRetention:
    """EU AI Act requires MinYears(10) retention."""

    def test_eu_ai_act_wire_code(self):
        assert ComplianceFramework.EU_AI_ACT.wire_code == 0x07

    def test_eu_ai_act_retention_10_years(self):
        assert ComplianceFramework.EU_AI_ACT.min_retention_years() == 10

    def test_eu_ai_act_not_immutable(self):
        assert ComplianceFramework.EU_AI_ACT.is_immutable() is False

    def test_eu_ai_act_not_deletion_capable(self):
        assert ComplianceFramework.EU_AI_ACT.is_deletion_capable() is False

    def test_eu_ai_act_deletion_after_10_years(self):
        assert ComplianceFramework.EU_AI_ACT.allows_deletion(10) is True
        assert ComplianceFramework.EU_AI_ACT.allows_deletion(9) is False
        assert ComplianceFramework.EU_AI_ACT.allows_deletion(11) is True

    def test_eu_ai_act_strictest_vs_soc2(self):
        """EU AI Act (10y) is stricter than SOC2 (7y)."""
        strictest = strictest_retention([
            ComplianceFramework.SOC2,
            ComplianceFramework.EU_AI_ACT,
        ])
        assert strictest == ComplianceFramework.EU_AI_ACT


class TestArticle12AuditScenario:
    """Full EU AI Act Article 12 compliance scenario."""

    def test_10_year_audit_chain(self, sample_agent_id, sample_execution_id):
        """Generate 10 years of monthly audit records, verify all IDs unique."""
        base_ns = 1_700_000_000_000_000_000
        month_ns = 30 * 24 * 3600 * 10**9  # ~30 days in nanoseconds
        record_ids = set()

        for month in range(120):  # 10 years × 12 months
            ts = base_ns + month * month_ns
            record_id = vcp_audit_record_id(ts, sample_agent_id, sample_execution_id)
            record_ids.add(record_id)

        assert len(record_ids) == 120  # All unique

    def test_multi_framework_record(self):
        """Record tagged with EU AI Act + GDPR → EU AI Act wins (strictest)."""
        strictest = strictest_retention([
            ComplianceFramework.GDPR,
            ComplianceFramework.EU_AI_ACT,
        ])
        assert strictest == ComplianceFramework.EU_AI_ACT

    def test_gdpr_deletion_still_possible(self):
        """GDPR records can be deleted immediately (DeletionCapable)."""
        assert ComplianceFramework.GDPR.allows_deletion(0) is True
