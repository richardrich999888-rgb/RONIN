"""
VCP v0.2.0 Production Validation Suite — Shared Fixtures & Algorithm Reimplementations.

Every function here MUST produce byte-identical output to the corresponding
Rust implementation in vcp-core/crates/. Correctness is verified via golden
values extracted from ``cargo test``.
"""

from __future__ import annotations

import enum
import hashlib
import math
import os
import struct
import time
from dataclasses import dataclass, field
from typing import Optional

import pytest

# ═══════════════════════════════════════════════════════════════════════════════
# Section 1: Physical Constants  (vcp-physics/src/constants.rs)
# ═══════════════════════════════════════════════════════════════════════════════

BOLTZMANN_K = 1.380649e-23          # J/K   (SI 2019 exact)
PLANCK_H = 6.62607015e-34           # J·s   (SI 2019 exact)
PLANCK_HBAR = 1.054571817e-34       # J·s   (h / 2π, CODATA 2018)
SPEED_OF_LIGHT = 299_792_458.0      # m/s   (SI exact)
LN_2 = 0.6931471805599453
PI = 3.141592653589793
LANDAUER_300K = BOLTZMANN_K * 300.0 * LN_2   # ~2.8727e-21 J
ML_OPS_PER_JOULE = 4.0 / PLANCK_H            # ~6.038e33 ops/J

# ═══════════════════════════════════════════════════════════════════════════════
# Section 2: Domain-Separated SHA-256  (vcp-commitment/src/domain_sha256.rs)
# ═══════════════════════════════════════════════════════════════════════════════

VALID_DOMAINS = frozenset([
    "input", "output", "model", "config", "checkpoint",
    "activation", "entropy", "fingerprint", "temporal", "tee_report",
])


def vcp_domain_tag(domain: str) -> bytes:
    """Compute the 32-byte domain tag for *domain*.

    Matches Rust: ``SHA-256("VCP/0.2/" || domain || "/" || len(domain) as u8)``.
    """
    tag_input = b"VCP/0.2/" + domain.encode("utf-8") + b"/" + bytes([len(domain)])
    return hashlib.sha256(tag_input).digest()


def vcp_commit_sha256(domain: str, data: bytes) -> bytes:
    """Two-step domain-separated SHA-256 commitment.

    Step 1: domain_tag = SHA-256("VCP/0.2/" || domain || "/" || len(domain))
    Step 2: commitment = SHA-256(domain_tag || data)
    """
    tag = vcp_domain_tag(domain)
    return hashlib.sha256(tag + data).digest()


def vcp_verify_commitment(domain: str, data: bytes, expected: bytes) -> bool:
    """Verify that *data* commits to *expected* under *domain*."""
    return vcp_commit_sha256(domain, data) == expected


# ═══════════════════════════════════════════════════════════════════════════════
# Section 3: Merkle Tree  (vcp-checkpoint/src/merkle.rs)
# ═══════════════════════════════════════════════════════════════════════════════

MERKLE_PREFIX = b"VCP-MERKLE/"


def vcp_merkle_hash_pair(left: bytes, right: bytes) -> bytes:
    """Hash an internal Merkle node: SHA-256("VCP-MERKLE/" || left || right)."""
    return hashlib.sha256(MERKLE_PREFIX + left + right).digest()


def vcp_merkle_root(leaves: list[bytes]) -> bytes:
    """Compute the Merkle root for *leaves*.

    - Empty list raises ValueError.
    - Single leaf: root = leaf (no hashing).
    - Odd count: last leaf hashed with itself.
    """
    if not leaves:
        raise ValueError("Empty leaf set")
    if len(leaves) == 1:
        return leaves[0]

    current = list(leaves)
    while len(current) > 1:
        next_level: list[bytes] = []
        for i in range(0, len(current), 2):
            left = current[i]
            right = current[i + 1] if i + 1 < len(current) else current[i]
            next_level.append(vcp_merkle_hash_pair(left, right))
        current = next_level
    return current[0]


def vcp_merkle_proof(leaves: list[bytes], index: int) -> list[tuple[bytes, bool]]:
    """Generate an inclusion proof for *leaves[index]*.

    Returns list of ``(sibling_hash, is_left)`` from leaf to root.
    ``is_left=True`` means the sibling is on the LEFT (so compute hash_pair(sibling, current)).
    """
    if not leaves or index < 0 or index >= len(leaves):
        raise ValueError("Invalid index")

    current_layer = list(leaves)
    proof: list[tuple[bytes, bool]] = []
    idx = index

    while len(current_layer) > 1:
        if len(current_layer) % 2 == 1:
            current_layer.append(current_layer[-1])

        if idx % 2 == 0:
            sibling = current_layer[idx + 1]
            proof.append((sibling, False))  # sibling is on the right
        else:
            sibling = current_layer[idx - 1]
            proof.append((sibling, True))  # sibling is on the left

        next_layer: list[bytes] = []
        for i in range(0, len(current_layer), 2):
            next_layer.append(vcp_merkle_hash_pair(current_layer[i], current_layer[i + 1]))
        current_layer = next_layer
        idx //= 2

    return proof


def vcp_verify_merkle_proof(
    leaf: bytes, proof: list[tuple[bytes, bool]], expected_root: bytes
) -> bool:
    """Verify a Merkle inclusion proof."""
    current = leaf
    for sibling, is_left in proof:
        if is_left:
            current = vcp_merkle_hash_pair(sibling, current)
        else:
            current = vcp_merkle_hash_pair(current, sibling)
    return current == expected_root


# ═══════════════════════════════════════════════════════════════════════════════
# Section 4: CRC-32C  (vcp-wire/src/frame.rs — Castagnoli polynomial)
# ═══════════════════════════════════════════════════════════════════════════════

_CRC32C_TABLE: list[int] | None = None


def _build_crc32c_table() -> list[int]:
    """Build a 256-entry CRC-32C lookup table (Castagnoli polynomial 0x82F63B78)."""
    table = []
    for i in range(256):
        crc = i
        for _ in range(8):
            if crc & 1:
                crc = (crc >> 1) ^ 0x82F63B78
            else:
                crc >>= 1
        table.append(crc)
    return table


def crc32c(data: bytes) -> int:
    """Compute CRC-32C (Castagnoli) checksum matching the Rust ``crc32c`` crate."""
    global _CRC32C_TABLE
    if _CRC32C_TABLE is None:
        _CRC32C_TABLE = _build_crc32c_table()

    crc = 0xFFFFFFFF
    for byte in data:
        crc = _CRC32C_TABLE[(crc ^ byte) & 0xFF] ^ (crc >> 8)
    return crc ^ 0xFFFFFFFF


# ═══════════════════════════════════════════════════════════════════════════════
# Section 5: Wire Frame  (vcp-wire/src/frame.rs)
# ═══════════════════════════════════════════════════════════════════════════════

VCP_MAGIC = b"VCP2"
VCP_VERSION = 0x0002
VCP_HEADER_SIZE = 28        # 4 + 2 + 2 + 16 + 4
VCP_MAX_PAYLOAD = 16_777_216  # 16 MB


@dataclass
class VCPFrame:
    msg_type: int
    msg_id: bytes          # 16 bytes
    payload: bytes

    def encode(self) -> bytes:
        """Encode to wire format with CRC-32C checksum."""
        if len(self.msg_id) != 16:
            raise ValueError("msg_id must be 16 bytes")
        if len(self.payload) > VCP_MAX_PAYLOAD:
            raise ValueError(f"Payload too large: {len(self.payload)} > {VCP_MAX_PAYLOAD}")

        header_and_payload = (
            VCP_MAGIC
            + struct.pack(">H", VCP_VERSION)
            + struct.pack(">H", self.msg_type)
            + self.msg_id
            + struct.pack(">I", len(self.payload))
            + self.payload
        )
        checksum = crc32c(header_and_payload)
        return header_and_payload + struct.pack(">I", checksum)

    @staticmethod
    def decode(data: bytes) -> "VCPFrame":
        """Decode from wire format, verifying magic and CRC-32C."""
        if len(data) < VCP_HEADER_SIZE + 4:
            raise ValueError("Truncated frame")

        magic = data[:4]
        if magic != VCP_MAGIC:
            raise ValueError(f"Invalid magic: {magic!r}")

        version = struct.unpack(">H", data[4:6])[0]
        if version != VCP_VERSION:
            raise ValueError(f"Unsupported version: {version:#06x}")

        msg_type = struct.unpack(">H", data[6:8])[0]
        msg_id = data[8:24]
        payload_len = struct.unpack(">I", data[24:28])[0]

        if payload_len > VCP_MAX_PAYLOAD:
            raise ValueError(f"Payload too large: {payload_len}")
        if len(data) < VCP_HEADER_SIZE + payload_len + 4:
            raise ValueError("Truncated frame")

        payload = data[28:28 + payload_len]
        stored_checksum = struct.unpack(">I", data[28 + payload_len:32 + payload_len])[0]
        computed_checksum = crc32c(data[:28 + payload_len])

        if stored_checksum != computed_checksum:
            raise ValueError(
                f"Checksum mismatch: stored={stored_checksum:#010x}, "
                f"computed={computed_checksum:#010x}"
            )

        return VCPFrame(msg_type=msg_type, msg_id=msg_id, payload=payload)


# ═══════════════════════════════════════════════════════════════════════════════
# Section 6: Verification Levels  (vcp-types/src/verification_level.rs)
# ═══════════════════════════════════════════════════════════════════════════════

class VerificationLevel(enum.IntEnum):
    SelfReported = 0
    CommitmentBound = 1
    CheckpointVerified = 2
    DVPVerified = 3
    TEEAttested = 4
    FormallyProven = 5

    def base_trust(self) -> float:
        return _BASE_TRUST[self]

    def label(self) -> str:
        return f"L{self.value}:{self.name}"

    @classmethod
    def from_u8(cls, code: int) -> "VerificationLevel":
        if 0 <= code <= 5:
            return cls(code)
        raise ValueError(f"Invalid verification level code: {code}")


_BASE_TRUST = {
    VerificationLevel.SelfReported: 0.0,
    VerificationLevel.CommitmentBound: 0.3,
    VerificationLevel.CheckpointVerified: 0.6,
    VerificationLevel.DVPVerified: 0.75,
    VerificationLevel.TEEAttested: 0.9,
    VerificationLevel.FormallyProven: 0.99,
}

ALL_LEVELS = list(VerificationLevel)


# ═══════════════════════════════════════════════════════════════════════════════
# Section 7: Cascade Algebra  (vcp-cascade/src/algebra.rs)
# ═══════════════════════════════════════════════════════════════════════════════

def compose(a: VerificationLevel, b: VerificationLevel) -> VerificationLevel:
    """Sequential delegation: weakest link.  compose(a, b) = min(a, b)."""
    return min(a, b)


def conjoin(a: VerificationLevel, b: VerificationLevel) -> VerificationLevel:
    """Parallel independent verification: strongest wins.  conjoin(a, b) = max(a, b)."""
    return max(a, b)


def weaken(current: VerificationLevel, target: VerificationLevel) -> VerificationLevel:
    """Downgrade to a lower level. Raises if target > current."""
    if target > current:
        raise ValueError(f"Cannot weaken {current.name} to higher level {target.name}")
    return target


def negotiate_level(
    requester_min: VerificationLevel,
    provider_max: VerificationLevel,
    governance_mandate: Optional[VerificationLevel] = None,
) -> VerificationLevel:
    """Negotiate verification level.

    effective_min = max(requester_min, governance_mandate)
    result = effective_min  (capped at provider_max)
    Fails if effective_min > provider_max.
    """
    effective_min = requester_min
    if governance_mandate is not None:
        effective_min = max(requester_min, governance_mandate)
    if effective_min > provider_max:
        raise ValueError(
            f"Negotiation failed: effective min {effective_min.name} > "
            f"provider max {provider_max.name}"
        )
    return effective_min


# ═══════════════════════════════════════════════════════════════════════════════
# Section 8: Physics Computations
# ═══════════════════════════════════════════════════════════════════════════════

def compute_model_irrev_ops(params: int, seq_len: int, precision_bits: int) -> int:
    """Irreversible bit operations for transformer inference.

    Formula: 2 * params * seq_len * precision_bits
    """
    return 2 * params * seq_len * precision_bits


def compute_landauer_floor(irrev_ops: int, temperature_kelvin: float) -> float:
    """Landauer energy floor: N * k_B * T * ln(2).

    Returns energy in joules.
    """
    if temperature_kelvin <= 0:
        raise ValueError("Temperature must be positive")
    if irrev_ops <= 0:
        raise ValueError("Irreversible operations must be positive")
    return irrev_ops * BOLTZMANN_K * temperature_kelvin * LN_2


def compute_ml_ceiling(energy_joules: float) -> float:
    """Margolus-Levitin computation rate ceiling: 4E/h ops/s."""
    if energy_joules <= 0:
        raise ValueError("Energy must be positive")
    return 4.0 * energy_joules / PLANCK_H


def compute_bekenstein_bound(radius_m: float, energy_j: float) -> float:
    """Bekenstein bound: max bits = (2 * pi * R * E) / (hbar * c * ln2)."""
    if radius_m <= 0 or energy_j <= 0:
        raise ValueError("Radius and energy must be positive")
    return (2.0 * PI * radius_m * energy_j) / (PLANCK_HBAR * SPEED_OF_LIGHT * LN_2)


def compute_min_proof_size(p_fa: float, p_fr: float) -> int:
    """Shannon minimum proof size in bits.

    L >= ceil(log2(1/p_fa)) + ceil(log2(1/p_fr))
    """
    if not (0 < p_fa < 1) or not (0 < p_fr < 1):
        raise ValueError("Probabilities must be in (0, 1)")
    bits_fa = math.ceil(math.log2(1.0 / p_fa))
    bits_fr = math.ceil(math.log2(1.0 / p_fr))
    return bits_fa + bits_fr


def verify_entropy_monotonicity(
    values: list[float],
) -> tuple[bool, list[tuple[int, float, float]]]:
    """Verify entropy is monotonically non-decreasing.

    Returns (is_monotonic, violations) where each violation is
    (index, previous_value, current_value).
    """
    violations: list[tuple[int, float, float]] = []
    for i in range(1, len(values)):
        if values[i] < values[i - 1]:
            violations.append((i, values[i - 1], values[i]))
    return (len(violations) == 0, violations)


def compute_pearson_correlation(x: list[float], y: list[float]) -> float:
    """Pearson correlation coefficient for TES comparison."""
    n = len(x)
    if n != len(y) or n < 2:
        raise ValueError("Sequences must have equal length >= 2")
    mean_x = sum(x) / n
    mean_y = sum(y) / n
    cov = sum((xi - mean_x) * (yi - mean_y) for xi, yi in zip(x, y))
    var_x = sum((xi - mean_x) ** 2 for xi in x)
    var_y = sum((yi - mean_y) ** 2 for yi in y)
    denom = math.sqrt(var_x * var_y)
    if denom == 0:
        return 0.0
    return cov / denom


# ═══════════════════════════════════════════════════════════════════════════════
# Section 9: Audit Record ID  (vcp-audit/src/record.rs)
# ═══════════════════════════════════════════════════════════════════════════════

AUDIT_PREFIX = b"VCP-AUDIT/"


def vcp_audit_record_id(
    timestamp_ns: int, agent_id: bytes, execution_id: bytes
) -> bytes:
    """Content-addressed audit record ID.

    SHA-256("VCP-AUDIT/" || timestamp_ns LE u64 || agent_id || execution_id)
    """
    if len(agent_id) != 32 or len(execution_id) != 32:
        raise ValueError("agent_id and execution_id must be 32 bytes each")
    payload = (
        AUDIT_PREFIX
        + struct.pack("<Q", timestamp_ns)
        + agent_id
        + execution_id
    )
    return hashlib.sha256(payload).digest()


# ═══════════════════════════════════════════════════════════════════════════════
# Section 10: Anomaly Indicators  (vcp-escalation/src/anomaly.rs)
# ═══════════════════════════════════════════════════════════════════════════════

class AnomalyIndicator(enum.Enum):
    EntropyDeviation = (0x01, 0.5, VerificationLevel.CheckpointVerified)
    ActivationDistributionShift = (0x02, 0.6, VerificationLevel.CheckpointVerified)
    TimingAnomaly = (0x03, 0.4, VerificationLevel.CheckpointVerified)
    CheckpointInconsistency = (0x04, 0.8, VerificationLevel.FormallyProven)
    TemporalAnchorFailure = (0x05, 1.0, VerificationLevel.FormallyProven)

    def __init__(self, code: int, severity: float, escalation_target: VerificationLevel):
        self.code = code
        self._severity = severity
        self._escalation_target = escalation_target

    def severity(self) -> float:
        return self._severity

    def recommended_escalation(self) -> VerificationLevel:
        return self._escalation_target


class EscalationPolicy(enum.Enum):
    Automatic = 0x01
    Notify = 0x02
    Suspend = 0x03
    Slash = 0x04


# ═══════════════════════════════════════════════════════════════════════════════
# Section 11: Trust Decay  (vcp-temporal/src/decay.rs)
# ═══════════════════════════════════════════════════════════════════════════════

class DecayType(enum.Enum):
    Step = "step"
    Linear = "linear"
    Exponential = "exponential"


@dataclass
class DecayConfig:
    decay_type: DecayType
    validity_seconds: float
    lambda_param: float = 1.0  # for exponential only


def compute_decay_factor(config: DecayConfig, elapsed_seconds: float) -> float:
    """Compute trust decay factor in [0.0, 1.0]."""
    if elapsed_seconds < 0:
        raise ValueError("Elapsed time cannot be negative")

    if config.decay_type == DecayType.Step:
        return 1.0 if elapsed_seconds < config.validity_seconds else 0.0
    elif config.decay_type == DecayType.Linear:
        if config.validity_seconds <= 0:
            return 0.0
        factor = 1.0 - elapsed_seconds / config.validity_seconds
        return max(0.0, factor)
    elif config.decay_type == DecayType.Exponential:
        return math.exp(-config.lambda_param * elapsed_seconds)
    else:
        raise ValueError(f"Unknown decay type: {config.decay_type}")


def compute_effective_trust(
    level: VerificationLevel,
    decay_factor: float,
    verification_rate: float = 1.0,
    confidence: float = 1.0,
) -> float:
    """effective_trust = base_trust(level) * decay * rate * confidence."""
    return level.base_trust() * decay_factor * verification_rate * confidence


# ═══════════════════════════════════════════════════════════════════════════════
# Section 12: Message Type Constants  (vcp-wire/src/messages.rs)
# ═══════════════════════════════════════════════════════════════════════════════

MSG_VERSION_HANDSHAKE     = 0x0001
MSG_SELF_ATTESTATION      = 0x0010
MSG_TEE_ATTESTATION       = 0x0011
MSG_COGNOPRINT_CHALLENGE  = 0x0012
MSG_COGNOPRINT_RESPONSE   = 0x0013
MSG_CHECKPOINT            = 0x0020
MSG_CHECKPOINT_PROOF      = 0x0021
MSG_EBEC                  = 0x0022
MSG_ZKML_REQUEST          = 0x0030
MSG_ZKML_PROOF            = 0x0031
MSG_ZKML_VERIFY           = 0x0032
MSG_DVP_CHALLENGE         = 0x0040
MSG_DVP_RESULT            = 0x0041
MSG_AVE_ESCALATION        = 0x0050
MSG_AUDIT_RECORD          = 0x0060
MSG_AUDIT_QUERY           = 0x0061
MSG_AUDIT_RESPONSE        = 0x0062
MSG_VTASK_SUBMIT          = 0x0070
MSG_VTASK_CLAIM           = 0x0071
MSG_VTASK_RESULT          = 0x0072
MSG_VTASK_CHALLENGE       = 0x0073
MSG_LBCC                  = 0x0080
MSG_ML_RATE               = 0x0081
MSG_TES                   = 0x0082
MSG_PHYSICS_RESULT        = 0x0083

ALL_MESSAGE_TYPES = [
    MSG_VERSION_HANDSHAKE, MSG_SELF_ATTESTATION, MSG_TEE_ATTESTATION,
    MSG_COGNOPRINT_CHALLENGE, MSG_COGNOPRINT_RESPONSE,
    MSG_CHECKPOINT, MSG_CHECKPOINT_PROOF, MSG_EBEC,
    MSG_ZKML_REQUEST, MSG_ZKML_PROOF, MSG_ZKML_VERIFY,
    MSG_DVP_CHALLENGE, MSG_DVP_RESULT, MSG_AVE_ESCALATION,
    MSG_AUDIT_RECORD, MSG_AUDIT_QUERY, MSG_AUDIT_RESPONSE,
    MSG_VTASK_SUBMIT, MSG_VTASK_CLAIM, MSG_VTASK_RESULT, MSG_VTASK_CHALLENGE,
    MSG_LBCC, MSG_ML_RATE, MSG_TES, MSG_PHYSICS_RESULT,
]

# ═══════════════════════════════════════════════════════════════════════════════
# Section 13: Compliance Frameworks  (vcp-audit/src/compliance.rs)
# ═══════════════════════════════════════════════════════════════════════════════

class ComplianceFramework(enum.Enum):
    SOC2 = (0x01, "SOC2", 7)                    # MinYears(7)
    HIPAA = (0x02, "HIPAA", 6)                   # MinYears(6)
    GDPR = (0x03, "GDPR", -1)                    # DeletionCapable
    PCI_DSS = (0x04, "PCI_DSS", 1)               # MinYears(1)
    FDA_21CFR11 = (0x05, "FDA_21CFR11", -2)       # Immutable
    FINRA = (0x06, "FINRA", 6)                   # MinYears(6)
    EU_AI_ACT = (0x07, "EU_AI_ACT", 10)           # MinYears(10)
    ISO_42001 = (0x08, "ISO_42001", 3)            # MinYears(3)
    NIST_AI_RMF = (0x09, "NIST_AI_RMF", 3)       # MinYears(3)

    def __init__(self, code: int, label: str, retention_years: int):
        self.code = code
        self._label = label
        self._retention_years = retention_years

    @property
    def wire_code(self) -> int:
        return self.code

    @property
    def display_label(self) -> str:
        return self._label

    def is_immutable(self) -> bool:
        return self._retention_years == -2

    def is_deletion_capable(self) -> bool:
        return self._retention_years == -1

    def min_retention_years(self) -> int | None:
        if self._retention_years > 0:
            return self._retention_years
        return None

    def allows_deletion(self, record_age_years: int) -> bool:
        if self.is_immutable():
            return False
        if self.is_deletion_capable():
            return True
        min_years = self.min_retention_years()
        if min_years is not None:
            return record_age_years >= min_years
        return True


def strictest_retention(frameworks: list[ComplianceFramework]) -> ComplianceFramework:
    """Return the framework with the strictest retention policy."""
    if not frameworks:
        raise ValueError("Empty framework list")
    # Immutable > longest MinYears > DeletionCapable
    def sort_key(fw: ComplianceFramework) -> tuple[int, int]:
        if fw.is_immutable():
            return (2, 999)
        min_y = fw.min_retention_years()
        if min_y is not None:
            return (1, min_y)
        return (0, 0)
    return max(frameworks, key=sort_key)


# ═══════════════════════════════════════════════════════════════════════════════
# Section 14: DVP Statistics  (vcp-differential/src/statistics.rs)
# ═══════════════════════════════════════════════════════════════════════════════

def kl_divergence(p: list[float], q: list[float], eps: float = 1e-10) -> float:
    """KL divergence D_KL(P || Q)."""
    return sum(
        pi * math.log(max(pi, eps) / max(qi, eps))
        for pi, qi in zip(p, q) if pi > 0
    )


def symmetric_kl(p: list[float], q: list[float]) -> float:
    """Symmetric KL = 0.5 * D_KL(P||Q) + 0.5 * D_KL(Q||P)."""
    return 0.5 * kl_divergence(p, q) + 0.5 * kl_divergence(q, p)


def spearman_rho(x: list[float], y: list[float]) -> float:
    """Spearman rank correlation coefficient."""
    n = len(x)
    if n != len(y) or n < 2:
        raise ValueError("Sequences must have equal length >= 2")
    rx = _ranks(x)
    ry = _ranks(y)
    d_sq = sum((a - b) ** 2 for a, b in zip(rx, ry))
    return 1.0 - (6.0 * d_sq) / (n * (n * n - 1))


def _ranks(values: list[float]) -> list[float]:
    """Compute ranks with average-rank tie handling."""
    indexed = sorted(enumerate(values), key=lambda t: t[1])
    ranks = [0.0] * len(values)
    i = 0
    while i < len(values):
        j = i
        while j < len(values) - 1 and indexed[j][1] == indexed[j + 1][1]:
            j += 1
        avg_rank = (i + j) / 2.0 + 1.0
        for k in range(i, j + 1):
            ranks[indexed[k][0]] = avg_rank
        i = j + 1
    return ranks


def softmax(logits: list[float]) -> list[float]:
    """Stable softmax."""
    max_val = max(logits)
    exps = [math.exp(x - max_val) for x in logits]
    total = sum(exps)
    return [e / total for e in exps]


# ═══════════════════════════════════════════════════════════════════════════════
# Section 15: Energy Profiling  (vcp-physics/src/landauer.rs)
# ═══════════════════════════════════════════════════════════════════════════════

# Empirical energy profiles (joules per inference) for common model sizes
ENERGY_PROFILES = {
    "1B":   {"min": 0.5,   "max": 2.0,   "typical": 1.0},
    "7B":   {"min": 3.0,   "max": 12.0,  "typical": 7.0},
    "13B":  {"min": 6.0,   "max": 25.0,  "typical": 14.0},
    "30B":  {"min": 15.0,  "max": 60.0,  "typical": 35.0},
    "70B":  {"min": 35.0,  "max": 150.0, "typical": 80.0},
    "405B": {"min": 200.0, "max": 800.0, "typical": 450.0},
}


def detect_substitution(
    claimed_model: str,
    measured_energy: float,
    threshold: float = 0.5,
) -> tuple[bool, float]:
    """Detect model substitution via energy profiling.

    Returns (substitution_detected, confidence).
    """
    profile = ENERGY_PROFILES.get(claimed_model)
    if profile is None:
        return (False, 0.0)

    if measured_energy < profile["min"] * threshold:
        deficit = 1.0 - (measured_energy / (profile["min"] * threshold))
        confidence = 0.5 + 0.5 * max(0.0, min(1.0, deficit))
        return (True, confidence)
    return (False, 0.0)


# ═══════════════════════════════════════════════════════════════════════════════
# Section 16: Cascade Proof ID  (vcp-cascade/src/cascade.rs)
# ═══════════════════════════════════════════════════════════════════════════════

CASCADE_PREFIX = b"VCP-CASCADE/"


def vcp_cascade_id(hop_data: list[bytes], cmdag_root: bytes) -> bytes:
    """Content-addressed cascade proof ID.

    SHA-256("VCP-CASCADE/" || hop_data[0] || ... || hop_data[n-1] || cmdag_root)
    """
    payload = CASCADE_PREFIX
    for hop in hop_data:
        payload += hop
    payload += cmdag_root
    return hashlib.sha256(payload).digest()


# ═══════════════════════════════════════════════════════════════════════════════
# Section 17: Temporal Anchor Chain  (vcp-temporal/src/anchor_chain.rs)
# ═══════════════════════════════════════════════════════════════════════════════

def vcp_temporal_anchor_id(prev_hash: bytes, proof_hash: bytes) -> bytes:
    """Compute temporal anchor ID using domain-separated commitment.

    anchor_id = commit_sha256("temporal", prev_hash || proof_hash)
    """
    return vcp_commit_sha256("temporal", prev_hash + proof_hash)


# ═══════════════════════════════════════════════════════════════════════════════
# Section 18: GPU / Environment Detection
# ═══════════════════════════════════════════════════════════════════════════════

def detect_gpu() -> dict:
    """Detect NVIDIA GPU availability."""
    try:
        import pynvml
        pynvml.nvmlInit()
        count = pynvml.nvmlDeviceGetCount()
        devices = []
        for i in range(count):
            handle = pynvml.nvmlDeviceGetHandleByIndex(i)
            name = pynvml.nvmlDeviceGetName(handle)
            devices.append({"index": i, "name": name if isinstance(name, str) else name.decode()})
        pynvml.nvmlShutdown()
        return {"available": True, "count": count, "devices": devices}
    except Exception:
        return {"available": False, "count": 0, "devices": []}


def detect_pytorch() -> dict:
    """Detect PyTorch availability."""
    try:
        import torch
        return {
            "available": True,
            "version": torch.__version__,
            "cuda": torch.cuda.is_available(),
            "device": "cuda" if torch.cuda.is_available() else "cpu",
        }
    except ImportError:
        return {"available": False, "version": None, "cuda": False, "device": "cpu"}


HAS_GPU = detect_gpu()["available"]
HAS_PYTORCH = detect_pytorch()["available"]
HAS_CUDA = detect_pytorch().get("cuda", False)

requires_gpu = pytest.mark.skipif(not HAS_GPU, reason="No NVIDIA GPU detected")
requires_pytorch = pytest.mark.skipif(not HAS_PYTORCH, reason="PyTorch not installed")
requires_cuda = pytest.mark.skipif(not HAS_CUDA, reason="CUDA not available")


# ═══════════════════════════════════════════════════════════════════════════════
# Section 19: Pytest Fixtures
# ═══════════════════════════════════════════════════════════════════════════════

@pytest.fixture
def sample_agent_id() -> bytes:
    return hashlib.sha256(b"test-agent-001").digest()


@pytest.fixture
def sample_execution_id() -> bytes:
    return hashlib.sha256(b"test-execution-001").digest()


@pytest.fixture
def sample_payload() -> bytes:
    return b"Hello, VCP validation suite!"


@pytest.fixture
def all_levels() -> list[VerificationLevel]:
    return list(VerificationLevel)
