"""
ÆON protocol: mint, transfer, decay, kinetic execution.

PoR (Proof-of-Reduction): MVP validates delta_s > 0 and optional proof ref;
ZK-STARK verification can be plugged in later.
"""

import hashlib
import math
import time
from typing import Callable, Optional

from aeon.erl import ERL
from aeon.types import Phi, PhiState, DECAY_RATE_LAMBDA, IMPACT_SCALAR_K


def _gen_id(owner: str, delta_s: float, ts: float) -> str:
    """Deterministic Phi id from owner, delta_s, timestamp."""
    raw = f"{owner}:{delta_s}:{ts}"
    return hashlib.sha256(raw.encode()).hexdigest()[:32]


def verify_por(proof_ref: Optional[str], delta_s: float) -> bool:
    """
    Proof-of-Reduction: MVP accepts delta_s > 0; proof_ref is optional.
    Production: ZK-STARK.verify(proof) && delta_s > 0.
    """
    return delta_s > 0


def mint_phi(
    erl: ERL,
    owner: str,
    delta_s: float,
    proof_ref: Optional[str] = None,
    k: float = IMPACT_SCALAR_K,
) -> Phi:
    """
    Mint Phi for verifiable entropy reduction. Φ_value = k * delta_s at mint.
    """
    if not verify_por(proof_ref, delta_s):
        raise ValueError("Invalid proof or delta_s <= 0")
    ts = time.time()
    phi_id = _gen_id(owner, delta_s, ts)
    value = k * delta_s
    phi = Phi(
        id=phi_id,
        owner=owner,
        delta_s=delta_s,
        value=value,
        timestamp=ts,
        state=PhiState.LATENT,
        proof_ref=proof_ref,
    )
    erl.append(phi)
    return phi


def transfer_phi(erl: ERL, phi_id: str, new_owner: str, current_owner: str) -> Phi:
    """Transfer Phi to new_owner. Caller must prove current_owner."""
    phi = erl.get(phi_id)
    if phi is None:
        raise ValueError("Phi not found")
    if phi.owner != current_owner:
        raise ValueError("Unauthorized")
    if phi.state != PhiState.LATENT:
        raise ValueError("Only latent Phi can be transferred")
    phi.owner = new_owner
    erl.update(phi)
    return phi


def decay_phi(
    erl: ERL,
    phi_id: str,
    current_time: Optional[float] = None,
    lambda_per_day: float = DECAY_RATE_LAMBDA,
) -> Phi:
    """
    Apply exponential decay: Φ_new = Φ_old * exp(-λ * Δt).
    λ in per-day; Δt in days.
    """
    phi = erl.get(phi_id)
    if phi is None:
        raise ValueError("Phi not found")
    if phi.state != PhiState.LATENT:
        return phi  # no decay for kinetic
    now = current_time if current_time is not None else time.time()
    dt_days = (now - phi.timestamp) / 86400.0
    phi.value = phi.value * math.exp(-lambda_per_day * dt_days)
    if phi.value < 1e-12:
        phi.value = 0.0
    erl.update(phi)
    return phi


def decay_all_phi(
    erl: ERL,
    current_time: Optional[float] = None,
    lambda_per_day: float = DECAY_RATE_LAMBDA,
) -> int:
    """Apply decay to all latent Phi; return count updated."""
    now = current_time if current_time is not None else time.time()
    count = 0
    for phi in erl.list_phi(state=PhiState.LATENT):
        decay_phi(erl, phi.id, current_time=now, lambda_per_day=lambda_per_day)
        count += 1
    return count


def execute_kinetic_contract(
    erl: ERL,
    phi_id: str,
    condition_met: bool,
    threshold: float,
    action: Optional[Callable[[Phi], None]] = None,
) -> Phi:
    """
    If condition_met and phi.value >= threshold, mark Phi as kinetic and run action.
    """
    phi = erl.get(phi_id)
    if phi is None:
        raise ValueError("Phi not found")
    if phi.state != PhiState.LATENT:
        raise ValueError("Phi already kinetic")
    if not condition_met or phi.value < threshold:
        raise ValueError("Condition not met or value below threshold")
    phi.state = PhiState.KINETIC
    erl.update(phi)
    if action is not None:
        action(phi)
    return phi
