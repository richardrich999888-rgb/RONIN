"""
ÆON type definitions: Phi (Potential Energy) and protocol constants.

First Law: Φ_total = Φ_latent + Φ_kinetic = C (conserved).
"""

from dataclasses import dataclass, field
from enum import Enum
from typing import Optional


class PhiState(str, Enum):
    """Latent = stored potential; kinetic = executed."""

    LATENT = "latent"
    KINETIC = "kinetic"


@dataclass(frozen=False)
class Phi:
    """
    Potential Energy unit: id, owner, entropy reduced (bits), value, timestamp, proof placeholder.
    Value decays: Φ(t) = Φ_0 * exp(-λ*t).
    """

    id: str
    owner: str
    delta_s: float  # Entropy reduced (bits)
    value: float
    timestamp: float  # Unix time at mint
    state: PhiState = PhiState.LATENT
    proof_ref: Optional[str] = None  # Placeholder for PoR / ZK-STARK ref

    def __post_init__(self) -> None:
        if self.delta_s <= 0:
            raise ValueError("delta_s must be positive")
        if self.value <= 0:
            raise ValueError("value must be positive")


# Protocol constants (from whitepaper)
DECAY_RATE_LAMBDA = 0.01  # per day; hourly step uses λ * (1/24)
IMPACT_SCALAR_K = 1.0  # Φ = k * delta_s at mint
FOUNDER_TAX_BPS = 30  # 0.3% = 30 basis points
