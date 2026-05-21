"""
Scenario 03 — Multi-Agent Delegation: Cascade Verification Algebra.

Proves: compose (weakest-link), conjoin (strongest), weaken, and negotiate
satisfy bounded distributive lattice laws. Chains preserve integrity.
"""
import hashlib
import itertools
import pytest

from conftest import (
    VerificationLevel, ALL_LEVELS,
    compose, conjoin, weaken, negotiate_level,
    vcp_cascade_id, vcp_commit_sha256,
)

L0 = VerificationLevel.SelfReported
L1 = VerificationLevel.CommitmentBound
L2 = VerificationLevel.CheckpointVerified
L3 = VerificationLevel.DVPVerified
L4 = VerificationLevel.TEEAttested
L5 = VerificationLevel.FormallyProven


class TestComposeWeakestLink:
    """compose(a, b) = min(a, b) — sequential delegation weakest link."""

    def test_basic_values(self):
        assert compose(L3, L1) == L1
        assert compose(L5, L0) == L0
        assert compose(L2, L2) == L2

    def test_commutativity(self):
        for a, b in itertools.product(ALL_LEVELS, repeat=2):
            assert compose(a, b) == compose(b, a), f"compose({a}, {b})"

    def test_associativity(self):
        for a, b, c in itertools.product(ALL_LEVELS, repeat=3):
            assert compose(compose(a, b), c) == compose(a, compose(b, c))

    def test_idempotency(self):
        for a in ALL_LEVELS:
            assert compose(a, a) == a

    def test_identity_is_l5(self):
        """L5 (FormallyProven) is the identity for compose."""
        for a in ALL_LEVELS:
            assert compose(a, L5) == a
            assert compose(L5, a) == a

    def test_annihilator_is_l0(self):
        """L0 absorbs everything: compose(a, L0) = L0."""
        for a in ALL_LEVELS:
            assert compose(a, L0) == L0

    def test_chain_of_delegates(self):
        """A → B(L3) → C(L2) → D(L4) = min(L3, L2, L4) = L2."""
        chain = [L3, L2, L4]
        result = chain[0]
        for level in chain[1:]:
            result = compose(result, level)
        assert result == L2

    def test_no_amplification(self):
        """compose never increases the level."""
        for a, b in itertools.product(ALL_LEVELS, repeat=2):
            assert compose(a, b) <= a
            assert compose(a, b) <= b


class TestConjoinStrongest:
    """conjoin(a, b) = max(a, b) — parallel independent verification."""

    def test_basic_values(self):
        assert conjoin(L1, L3) == L3
        assert conjoin(L0, L5) == L5
        assert conjoin(L2, L2) == L2

    def test_commutativity(self):
        for a, b in itertools.product(ALL_LEVELS, repeat=2):
            assert conjoin(a, b) == conjoin(b, a)

    def test_associativity(self):
        for a, b, c in itertools.product(ALL_LEVELS, repeat=3):
            assert conjoin(conjoin(a, b), c) == conjoin(a, conjoin(b, c))

    def test_idempotency(self):
        for a in ALL_LEVELS:
            assert conjoin(a, a) == a

    def test_identity_is_l0(self):
        for a in ALL_LEVELS:
            assert conjoin(a, L0) == a

    def test_absorber_is_l5(self):
        for a in ALL_LEVELS:
            assert conjoin(a, L5) == L5


class TestDistributiveLaw:
    """compose distributes over conjoin and vice-versa."""

    def test_compose_distributes_over_conjoin(self):
        """compose(a, conjoin(b, c)) = conjoin(compose(a, b), compose(a, c))."""
        for a, b, c in itertools.product(ALL_LEVELS, repeat=3):
            lhs = compose(a, conjoin(b, c))
            rhs = conjoin(compose(a, b), compose(a, c))
            assert lhs == rhs, f"a={a}, b={b}, c={c}"

    def test_conjoin_distributes_over_compose(self):
        """conjoin(a, compose(b, c)) = compose(conjoin(a, b), conjoin(a, c))."""
        for a, b, c in itertools.product(ALL_LEVELS, repeat=3):
            lhs = conjoin(a, compose(b, c))
            rhs = compose(conjoin(a, b), conjoin(a, c))
            assert lhs == rhs, f"a={a}, b={b}, c={c}"


class TestWeaken:
    """Weaken: downgrade only, never upgrade."""

    def test_valid_weaken(self):
        assert weaken(L5, L3) == L3
        assert weaken(L3, L0) == L0
        assert weaken(L2, L2) == L2

    def test_cannot_strengthen(self):
        with pytest.raises(ValueError):
            weaken(L2, L5)
        with pytest.raises(ValueError):
            weaken(L0, L1)


class TestNegotiation:
    """Level negotiation: max(requester_min, mandate) ≤ provider_max."""

    def test_basic_negotiation(self):
        assert negotiate_level(L1, L3) == L1

    def test_governance_raises_floor(self):
        result = negotiate_level(L1, L5, governance_mandate=L3)
        assert result == L3

    def test_provider_ceiling(self):
        """Fails if effective min > provider max."""
        with pytest.raises(ValueError, match="Negotiation failed"):
            negotiate_level(L4, L2)

    def test_governance_causes_failure(self):
        """Governance mandate can make negotiation impossible."""
        with pytest.raises(ValueError, match="Negotiation failed"):
            negotiate_level(L1, L2, governance_mandate=L4)

    def test_all_valid_combinations(self):
        for req, prov in itertools.product(ALL_LEVELS, repeat=2):
            if req <= prov:
                result = negotiate_level(req, prov)
                assert req <= result <= prov


class TestCascadeProofID:
    """Content-addressed cascade proof IDs."""

    def test_deterministic(self):
        hops = [b"\x01" * 32, b"\x02" * 32]
        root = b"\x03" * 32
        id1 = vcp_cascade_id(hops, root)
        id2 = vcp_cascade_id(hops, root)
        assert id1 == id2

    def test_hop_order_matters(self):
        hops_a = [b"\x01" * 32, b"\x02" * 32]
        hops_b = [b"\x02" * 32, b"\x01" * 32]
        root = b"\x03" * 32
        assert vcp_cascade_id(hops_a, root) != vcp_cascade_id(hops_b, root)

    def test_different_root_different_id(self):
        hops = [b"\x01" * 32]
        id1 = vcp_cascade_id(hops, b"\xAA" * 32)
        id2 = vcp_cascade_id(hops, b"\xBB" * 32)
        assert id1 != id2
