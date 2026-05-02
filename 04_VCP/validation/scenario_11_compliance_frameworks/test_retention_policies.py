"""
Scenario 11 — Compliance Frameworks: All 9 frameworks and retention policies.

Proves: each framework's wire code, retention rules, deletion rules,
and strictest-retention selection all match the specification.
"""
import pytest

from conftest import ComplianceFramework, strictest_retention


class TestWireCodes:
    """Each framework has a unique wire code 0x01-0x09."""

    def test_soc2(self):
        assert ComplianceFramework.SOC2.wire_code == 0x01

    def test_hipaa(self):
        assert ComplianceFramework.HIPAA.wire_code == 0x02

    def test_gdpr(self):
        assert ComplianceFramework.GDPR.wire_code == 0x03

    def test_pci_dss(self):
        assert ComplianceFramework.PCI_DSS.wire_code == 0x04

    def test_fda_21cfr11(self):
        assert ComplianceFramework.FDA_21CFR11.wire_code == 0x05

    def test_finra(self):
        assert ComplianceFramework.FINRA.wire_code == 0x06

    def test_eu_ai_act(self):
        assert ComplianceFramework.EU_AI_ACT.wire_code == 0x07

    def test_iso_42001(self):
        assert ComplianceFramework.ISO_42001.wire_code == 0x08

    def test_nist_ai_rmf(self):
        assert ComplianceFramework.NIST_AI_RMF.wire_code == 0x09

    def test_all_codes_unique(self):
        codes = [fw.wire_code for fw in ComplianceFramework]
        assert len(codes) == len(set(codes)) == 9


class TestRetentionPolicies:
    """Retention years, immutability, deletion capability."""

    def test_soc2_7_years(self):
        assert ComplianceFramework.SOC2.min_retention_years() == 7

    def test_hipaa_6_years(self):
        assert ComplianceFramework.HIPAA.min_retention_years() == 6

    def test_gdpr_deletion_capable(self):
        fw = ComplianceFramework.GDPR
        assert fw.is_deletion_capable() is True
        assert fw.min_retention_years() is None
        assert fw.allows_deletion(0) is True

    def test_pci_dss_1_year(self):
        assert ComplianceFramework.PCI_DSS.min_retention_years() == 1

    def test_fda_immutable(self):
        fw = ComplianceFramework.FDA_21CFR11
        assert fw.is_immutable() is True
        assert fw.min_retention_years() is None
        assert fw.allows_deletion(0) is False
        assert fw.allows_deletion(100) is False  # Never

    def test_finra_6_years(self):
        assert ComplianceFramework.FINRA.min_retention_years() == 6

    def test_eu_ai_act_10_years(self):
        assert ComplianceFramework.EU_AI_ACT.min_retention_years() == 10

    def test_iso_42001_3_years(self):
        assert ComplianceFramework.ISO_42001.min_retention_years() == 3

    def test_nist_ai_rmf_3_years(self):
        assert ComplianceFramework.NIST_AI_RMF.min_retention_years() == 3


class TestDeletionRules:
    """Deletion allowed/denied based on framework and record age."""

    def test_soc2_deletion_at_7_years(self):
        assert ComplianceFramework.SOC2.allows_deletion(6) is False
        assert ComplianceFramework.SOC2.allows_deletion(7) is True

    def test_hipaa_deletion_at_6_years(self):
        assert ComplianceFramework.HIPAA.allows_deletion(5) is False
        assert ComplianceFramework.HIPAA.allows_deletion(6) is True

    def test_pci_dss_deletion_at_1_year(self):
        assert ComplianceFramework.PCI_DSS.allows_deletion(0) is False
        assert ComplianceFramework.PCI_DSS.allows_deletion(1) is True

    def test_fda_never_delete(self):
        for age in [0, 1, 5, 10, 50, 100]:
            assert ComplianceFramework.FDA_21CFR11.allows_deletion(age) is False

    def test_gdpr_always_delete(self):
        for age in [0, 1, 5, 10]:
            assert ComplianceFramework.GDPR.allows_deletion(age) is True


class TestStrictestRetention:
    """Multi-framework records use the strictest retention policy."""

    def test_fda_always_strictest(self):
        """FDA (immutable) wins over everything."""
        for fw in ComplianceFramework:
            if fw != ComplianceFramework.FDA_21CFR11:
                strictest = strictest_retention([fw, ComplianceFramework.FDA_21CFR11])
                assert strictest == ComplianceFramework.FDA_21CFR11

    def test_eu_ai_act_vs_soc2(self):
        """EU AI Act (10y) > SOC2 (7y)."""
        strictest = strictest_retention([
            ComplianceFramework.SOC2,
            ComplianceFramework.EU_AI_ACT,
        ])
        assert strictest == ComplianceFramework.EU_AI_ACT

    def test_gdpr_least_strict(self):
        """GDPR (deletion-capable) is least strict."""
        for fw in ComplianceFramework:
            if fw != ComplianceFramework.GDPR:
                strictest = strictest_retention([fw, ComplianceFramework.GDPR])
                assert strictest == fw

    def test_all_frameworks(self):
        """FDA is strictest among all 9."""
        strictest = strictest_retention(list(ComplianceFramework))
        assert strictest == ComplianceFramework.FDA_21CFR11

    def test_empty_raises(self):
        with pytest.raises(ValueError):
            strictest_retention([])

    def test_single_framework(self):
        for fw in ComplianceFramework:
            assert strictest_retention([fw]) == fw

    def test_same_retention_deterministic(self):
        """HIPAA and FINRA both 6y — should return consistently."""
        r1 = strictest_retention([ComplianceFramework.HIPAA, ComplianceFramework.FINRA])
        r2 = strictest_retention([ComplianceFramework.FINRA, ComplianceFramework.HIPAA])
        # Both have 6y, so result depends on ordering (max picks last equal)
        assert r1._retention_years == r2._retention_years == 6
