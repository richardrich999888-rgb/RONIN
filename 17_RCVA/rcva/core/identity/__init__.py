"""core.identity — Node Identity (Phase 2)."""
from .signer import (
    Signer,
    SoftwareSigner,
    HardwareStubSigner,
    HardwareUnavailable,
    SOFTWARE_MODE,
    HARDWARE_MODE,
    load_signer,
    load_or_create_software_key,
)
from .sidecar import (
    build_sidecar,
    encode_sidecar,
    decode_sidecar,
    verify_sidecar,
    export_public_key,
)

__all__ = [
    "Signer",
    "SoftwareSigner",
    "HardwareStubSigner",
    "HardwareUnavailable",
    "SOFTWARE_MODE",
    "HARDWARE_MODE",
    "load_signer",
    "load_or_create_software_key",
    "build_sidecar",
    "encode_sidecar",
    "decode_sidecar",
    "verify_sidecar",
    "export_public_key",
]
