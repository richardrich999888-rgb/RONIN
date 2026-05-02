"""
Entropic Reduction Ledger (ERL): graph-based ledger of Φ units.

DAG of nodes (Phi) and edges (causal/transfer links). MVP uses in-memory graph;
Neo4j adapter can be added for scale.
"""

from __future__ import annotations

import time
from typing import Dict, List, Optional

from aeon.types import Phi, PhiState


class ERL:
    """
    Ledger: index of Phi by id; optional DAG edges for causal graph.
    Thread-unsafe; single process MVP.
    """

    def __init__(self) -> None:
        self._phi: Dict[str, Phi] = {}
        self._edges: List[tuple[str, str]] = []  # (from_id, to_id) causal/transfer

    def append(self, phi: Phi) -> None:
        """Append a Phi unit to the ledger."""
        if phi.id in self._phi:
            raise ValueError(f"Phi id already exists: {phi.id}")
        self._phi[phi.id] = phi

    def get(self, phi_id: str) -> Optional[Phi]:
        """Return Phi by id or None."""
        return self._phi.get(phi_id)

    def update(self, phi: Phi) -> None:
        """Update existing Phi (e.g. after decay or transfer)."""
        if phi.id not in self._phi:
            raise ValueError(f"Phi not found: {phi.id}")
        self._phi[phi.id] = phi

    def add_edge(self, from_id: str, to_id: str) -> None:
        """Record causal/transfer edge in DAG."""
        if from_id not in self._phi or to_id not in self._phi:
            raise ValueError("Both nodes must exist")
        self._edges.append((from_id, to_id))

    def list_phi(
        self,
        owner: Optional[str] = None,
        state: Optional[PhiState] = None,
    ) -> List[Phi]:
        """List Phi units, optionally filtered by owner and/or state."""
        out = list(self._phi.values())
        if owner is not None:
            out = [p for p in out if p.owner == owner]
        if state is not None:
            out = [p for p in out if p.state == state]
        return out

    def total_latent_value(self, owner: Optional[str] = None) -> float:
        """Sum value of all latent Phi, optionally per owner."""
        return sum(
            p.value for p in self.list_phi(owner=owner) if p.state == PhiState.LATENT
        )
