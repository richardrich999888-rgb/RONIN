"""
ÆON: Protocol for Potential Energy (Φ).

Commoditizes potential via Entropic Reduction Ledger (ERL):
Φ minted by entropy-reducing actions, decays if unused, executable via kinetic contracts.
"""

from aeon.types import Phi, PhiState
from aeon.erl import ERL
from aeon.protocol import mint_phi, transfer_phi, decay_phi, execute_kinetic_contract

__all__ = [
    "Phi",
    "PhiState",
    "ERL",
    "mint_phi",
    "transfer_phi",
    "decay_phi",
    "execute_kinetic_contract",
]
