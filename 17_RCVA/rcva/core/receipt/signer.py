"""
Ed25519 software signer — Phase 1 implementation.

Key is generated on first run and stored at a configured path (mode 0600).
Phase 2 adds hardware-backed mode (TPM/HSM). The interface is identical;
only the key-storage layer changes.
"""

import os
import stat
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import (
    Ed25519PrivateKey,
    Ed25519PublicKey,
)
from cryptography.hazmat.primitives.serialization import (
    Encoding,
    NoEncryption,
    PrivateFormat,
    PublicFormat,
)


def public_key_bytes(pub: Ed25519PublicKey) -> bytes:
    """Raw 32-byte Ed25519 public key."""
    return pub.public_bytes(Encoding.Raw, PublicFormat.Raw)


class SoftwareSigner:
    """
    Ed25519 signer backed by a key file on disk.
    Private key bytes never leave this object after loading.
    """

    def __init__(self, private_key: Ed25519PrivateKey) -> None:
        self._key = private_key
        self._pub_bytes = public_key_bytes(private_key.public_key())

    @property
    def signer_id(self) -> bytes:
        """Raw 32-byte public key, used as signer_id in receipts."""
        return self._pub_bytes

    def sign(self, body_bytes: bytes) -> bytes:
        """Return a 64-byte Ed25519 signature over body_bytes."""
        return self._key.sign(body_bytes)

    def verify(self, body_bytes: bytes, signature: bytes) -> bool:
        """Verify a signature produced by this signer. Returns True or False."""
        try:
            self._key.public_key().verify(signature, body_bytes)
            return True
        except Exception:
            return False


def load_or_create_key(key_path: str | Path) -> SoftwareSigner:
    """
    Load an Ed25519 private key from key_path (PEM, mode 0600).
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
    from cryptography.hazmat.primitives.serialization import load_pem_private_key
    key = load_pem_private_key(pem, password=None)
    return SoftwareSigner(key)


def verify_detached(signer_id: bytes, body_bytes: bytes, signature: bytes) -> bool:
    """
    Verify an Ed25519 signature without a SoftwareSigner instance.
    signer_id must be the raw 32-byte public key.
    """
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
        pub = Ed25519PublicKey.from_public_bytes(signer_id)
        pub.verify(signature, body_bytes)
        return True
    except Exception:
        return False
