"""
KAIRON inter-service request signing (PRISM side).

Verifies that incoming requests carry a valid HMAC-SHA256 signature.
See gateway/src/signing.rs for the canonical signing specification.
"""
import hashlib
import hmac
import os
import time
from fastapi import HTTPException, Request

# Maximum allowed clock skew between services (milliseconds)
_MAX_SKEW_MS = 60_000


def _now_ms() -> int:
    return int(time.time() * 1000)


def _compute_sig(secret: str, service: str, timestamp_ms: int, request_id: str) -> str:
    """
    HMAC-SHA256(secret, "<service>:<timestamp_ms>:<request_id>")
    Returns lowercase hex digest.
    """
    msg = f"{service}:{timestamp_ms}:{request_id}".encode()
    return hmac.new(secret.encode(), msg, hashlib.sha256).hexdigest()


def verify_request(request: Request, secret: str) -> None:
    """
    Raise HTTPException(401) if the request is missing or has an invalid
    KAIRON inter-service signature.
    """
    headers = request.headers

    service    = headers.get("x-kairon-service")
    ts_str     = headers.get("x-kairon-timestamp")
    request_id = headers.get("x-kairon-request-id")
    sig        = headers.get("x-kairon-sig")

    if not all([service, ts_str, request_id, sig]):
        missing = [
            name for name, val in [
                ("X-Kairon-Service", service),
                ("X-Kairon-Timestamp", ts_str),
                ("X-Kairon-Request-Id", request_id),
                ("X-Kairon-Sig", sig),
            ] if not val
        ]
        raise HTTPException(status_code=401, detail=f"Missing headers: {missing}")

    try:
        ts_ms = int(ts_str)
    except ValueError:
        raise HTTPException(status_code=401, detail="X-Kairon-Timestamp is not an integer")

    skew = abs(_now_ms() - ts_ms)
    if skew > _MAX_SKEW_MS:
        raise HTTPException(
            status_code=401,
            detail=f"Timestamp skew {skew}ms exceeds {_MAX_SKEW_MS}ms window",
        )

    expected = _compute_sig(secret, service, ts_ms, request_id)

    # hmac.compare_digest prevents timing attacks
    if not hmac.compare_digest(expected, sig.lower()):
        raise HTTPException(status_code=401, detail="Signature verification failed")
