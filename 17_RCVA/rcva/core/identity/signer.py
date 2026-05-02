"""
core/identity/signer.py — Node Identity (Phase 2, Task 2.1).

Defines the Signer abstract interface and two implementations:
  - SoftwareSigner: Ed25519 key stored at a configured path (mode 0600).
  - HardwareStubSigner: stub that raises HardwareUnavailable unless real
    hardware is present. In Phase 2 no physical TPM/HSM is required; the
    stub exists so the interface is exercised and config-driven selection works.

The orchestration layer never sees raw private-key bytes.  Only the
`signer_id` property (raw 32-byte Ed25519 public key) and the `sign()`
method are exposed externally.

Configuration lives in runtime/node_identity.toml (see load_signer()).
"""

from __future__ import annotations

import abc
import os
import stat
from pathlib import Path
from typing import Optional

from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from cryptography.hazmat.primitives.serialization import (
    Encoding,
    NoEncryption,
    PrivateFormat,
    PublicFormat,
    load_pem_private_key,
)


# ── Public constants ────────────────────────────────────────────────────────

SOFTWARE_MODE = "software"
HARDWARE_MODE = "hardware"
VALID_MODES = (SOFTWARE_MODE, HARDWARE_MODE)


class HardwareUnavailable(RuntimeError):
    """Raised when hardware mode is configured but no TPM/HSM is present."""


# ── Abstract interface ──────────────────────────────────────────────────────

class Signer(abc.ABC):
    """
    Minimal signing interface.  Private key bytes never cross this boundary.
    """

    @property
    @abc.abstractmethod
    def signer_id(self) -> bytes:
        """Raw 32-byte Ed25519 public key."""

    @property
    @abc.abstractmethod
    def mode(self) -> str:
        """'software' or 'hardware' — recorded in every sidecar."""

    @abc.abstractmethod
    def sign(self, body_bytes: bytes) -> bytes:
        """Return a 64-byte Ed25519 signature over body_bytes."""


# ── Software implementation ─────────────────────────────────────────────────

def _pub_raw(pub: Ed25519PublicKey) -> bytes:
    return pub.public_bytes(Encoding.Raw, PublicFormat.Raw)


class SoftwareSigner(Signer):
    """
    Ed25519 signer backed by a PEM key file.  Key is generated on first run
    and stored at key_path with mode 0600.
    """

    def __init__(self, private_key: Ed25519PrivateKey) -> None:
        self._key = private_key
        self._pub = _pub_raw(private_key.public_key())

    @property
    def signer_id(self) -> bytes:
        return self._pub

    @property
    def mode(self) -> str:
        return SOFTWARE_MODE

    def sign(self, body_bytes: bytes) -> bytes:
        return self._key.sign(body_bytes)


def load_or_create_software_key(key_path: str | Path) -> SoftwareSigner:
    """
    Load (or generate) a software Ed25519 key at key_path.

    Creates a new key if the file does not exist.
    Refuses to load if file permissions are not 0600.
    """
    path = Path(key_path)

    if not path.exists():
        key = Ed25519PrivateKey.generate()
        pem = key.private_bytes(Encoding.PEM, PrivateFormat.PKCS8, NoEncryption())
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(pem)
        os.chmod(path, stat.S_IRUSR | stat.S_IWUSR)
        return SoftwareSigner(key)

    file_mode = stat.S_IMODE(path.stat().st_mode)
    if file_mode != 0o600:
        raise PermissionError(
            f"Key file {path} has mode {oct(file_mode)}, expected 0600. "
            "Fix with: chmod 600 " + str(path)
        )

    pem = path.read_bytes()
    key = load_pem_private_key(pem, password=None)
    return SoftwareSigner(key)


# ── Hardware stub ───────────────────────────────────────────────────────────

class HardwareStubSigner(Signer):
    """
    Stub for TPM 2.0 / external HSM (e.g. YubiHSM).

    This implementation always raises HardwareUnavailable on sign() because
    no hardware interface is wired in Phase 2.  It exists so that:
      1. The Signer interface is exercised with both implementations in tests.
      2. The node refuses to start when hardware mode is configured but no
         hardware is present (see load_signer()).
    """

    def __init__(self, reason: str = "TPM/HSM not present in this environment") -> None:
        self._reason = reason

    @property
    def signer_id(self) -> bytes:
        raise HardwareUnavailable(self._reason)

    @property
    def mode(self) -> str:
        return HARDWARE_MODE

    def sign(self, body_bytes: bytes) -> bytes:
        raise HardwareUnavailable(self._reason)


# ── Config-driven factory ───────────────────────────────────────────────────

def load_signer(
    mode: str,
    key_path: Optional[str | Path] = None,
) -> Signer:
    """
    Return a Signer according to *mode*.

    software:   Loads/creates key at key_path (required).
    hardware:   Attempts to instantiate real hardware signer.  In Phase 2 no
                real hardware interface is implemented; the stub raises
                HardwareUnavailable immediately, causing the node to refuse
                to start as required by acceptance/phase_2.md Task 2.1.
    """
    if mode not in VALID_MODES:
        raise ValueError(f"Unknown signer mode {mode!r}. Valid: {VALID_MODES}")

    if mode == SOFTWARE_MODE:
        if key_path is None:
            raise ValueError("key_path is required for software mode")
        return load_or_create_software_key(key_path)

    # Hardware mode — attempt hardware, fail loudly if absent.
    stub = HardwareStubSigner()
    # Eagerly probe: calling signer_id would raise; instead, raise a
    # startup error with a clear message so operators know why the node
    # refused to start.
    raise HardwareUnavailable(
        "Node configured for hardware signing mode but no TPM/HSM interface "
        "is available in this environment.  Either install hardware support or "
        "set mode = 'software' in runtime/node_identity.toml."
    )
