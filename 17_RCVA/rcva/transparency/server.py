"""
transparency/server.py — HTTP Transparency Log Service (Phase 2, Task 2.4).

Three endpoints:
  POST /v1/batches           Submit a batch commitment (CBOR body).
                             Returns JSON with server-side inclusion proof.
  GET  /v1/batches/{batch_id} Retrieve a stored batch commitment (CBOR).
  GET  /v1/log/sth           Latest signed tree head (CBOR).

Authentication:
  Every POST /v1/batches request must include an X-Node-Signature header:
  Ed25519 signature (hex-encoded) over the raw CBOR body, signed by the
  node's private key.  The service verifies this against the signer_id
  embedded in the commitment.

  This ensures only the node that built the commitment can submit it.
  Unknown nodes (signer_id not in the registered node list) are rejected.

  For the prototype, the "registered nodes" list is the set of signer_ids
  ever successfully submitted.  A production service would maintain an
  explicit allowlist.

Usage (programmatic, not CLI):
  from transparency.server import TransparencyServer
  server = TransparencyServer(store, registered_nodes=[...])
  server.handle(method, path, headers, body) → (status_code, content_type, body)
"""

from __future__ import annotations

import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from typing import Optional

import cbor2

from transparency.store import BatchStore, verify_sth


class TransparencyApp:
    """
    Pure request handler (no sockets).  TestClient talks directly to this.
    Returns (status: int, content_type: str, body: bytes).
    """

    def __init__(
        self,
        store: BatchStore,
        registered_nodes: Optional[list[bytes]] = None,
    ) -> None:
        self._store = store
        # None = accept any valid signature; list = require signer_id in set.
        self._registered: Optional[set[bytes]] = (
            set(registered_nodes) if registered_nodes is not None else None
        )

    def handle(
        self,
        method: str,
        path: str,
        headers: dict[str, str],
        body: bytes,
    ) -> tuple[int, str, bytes]:
        """Route a request and return (status, content_type, body)."""
        if method == "POST" and path == "/v1/batches":
            return self._post_batch(headers, body)
        if method == "GET" and path.startswith("/v1/batches/"):
            batch_id_hex = path[len("/v1/batches/"):]
            return self._get_batch(batch_id_hex)
        if method == "GET" and path == "/v1/log/sth":
            return self._get_sth()
        return 404, "application/json", json.dumps({"error": "not found"}).encode()

    # ── POST /v1/batches ─────────────────────────────────────────────────────

    def _post_batch(self, headers: dict[str, str], body: bytes) -> tuple[int, str, bytes]:
        # Decode commitment.
        try:
            d = cbor2.loads(body)
        except Exception as exc:
            return 400, "application/json", _err(f"CBOR decode failed: {exc}")

        if not isinstance(d, dict):
            return 400, "application/json", _err("body must be a CBOR map")

        # Verify request-level signature (X-Node-Signature).
        sig_hex = headers.get("x-node-signature", "")
        if not sig_hex:
            return 401, "application/json", _err("missing X-Node-Signature header")
        try:
            sig = bytes.fromhex(sig_hex)
        except ValueError:
            return 400, "application/json", _err("X-Node-Signature is not valid hex")

        signer_id = d.get("signer_id")
        if signer_id is None:
            return 400, "application/json", _err("missing signer_id in commitment")

        if not _verify_request_sig(bytes(signer_id), body, sig):
            return 401, "application/json", _err("X-Node-Signature verification failed")

        # Check node registration.
        if self._registered is not None and bytes(signer_id) not in self._registered:
            return 403, "application/json", _err("node not registered")

        # Submit to store.
        try:
            result = self._store.submit(d)
        except ValueError as exc:
            return 400, "application/json", _err(str(exc))

        # Serialise result (convert bytes to hex for JSON transport).
        resp = {
            "status":     result["status"],
            "batch_id":   bytes(result["batch_id"]).hex(),
            "log_index":  result["log_index"],
            "inclusion_proof": _proof_to_json(result["inclusion_proof"]),
            "sth":        _sth_to_json(result["sth"]),
        }
        return 200, "application/json", json.dumps(resp).encode()

    # ── GET /v1/batches/{batch_id} ────────────────────────────────────────────

    def _get_batch(self, batch_id_hex: str) -> tuple[int, str, bytes]:
        commitment = self._store.get_batch(batch_id_hex)
        if commitment is None:
            return 404, "application/json", _err("batch not found")
        return 200, "application/cbor", cbor2.dumps(commitment, canonical=True)

    # ── GET /v1/log/sth ───────────────────────────────────────────────────────

    def _get_sth(self) -> tuple[int, str, bytes]:
        sth = self._store.get_sth()
        if sth is None:
            return 404, "application/json", _err("no signed tree head yet")
        return 200, "application/cbor", cbor2.dumps(sth, canonical=True)


# ── Helpers ──────────────────────────────────────────────────────────────────

def _err(msg: str) -> bytes:
    return json.dumps({"error": msg}).encode()


def _verify_request_sig(signer_id: bytes, body: bytes, sig: bytes) -> bool:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    try:
        pub = Ed25519PublicKey.from_public_bytes(signer_id)
        pub.verify(sig, body)
        return True
    except Exception:
        return False


def _proof_to_json(proof_dict: dict) -> dict:
    return {
        "leaf_index": proof_dict["leaf_index"],
        "leaf_count": proof_dict["leaf_count"],
        "root":       bytes(proof_dict["root"]).hex(),
        "path": [
            {"hash": bytes(step["hash"]).hex(), "side": step["side"]}
            for step in proof_dict["path"]
        ],
    }


def _sth_to_json(sth: dict) -> dict:
    return {
        "sth_version":  sth["sth_version"],
        "tree_size":    sth["tree_size"],
        "root_hash":    bytes(sth["root_hash"]).hex(),
        "timestamp_ns": sth["timestamp_ns"],
        "signer_id":    bytes(sth["signer_id"]).hex(),
        "signature":    bytes(sth["signature"]).hex(),
    }


# ── Standalone HTTP server (for demo/integration use) ────────────────────────

def run_server(app: TransparencyApp, host: str = "127.0.0.1", port: int = 8765) -> None:
    """Run a blocking HTTP server backed by *app*."""

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):  # silence request logs
            pass

        def _read_body(self) -> bytes:
            length = int(self.headers.get("Content-Length", 0))
            return self.rfile.read(length) if length else b""

        def _dispatch(self, method: str) -> None:
            body = self._read_body() if method == "POST" else b""
            headers = {k.lower(): v for k, v in self.headers.items()}
            status, ctype, resp_body = app.handle(method, self.path, headers, body)
            self.send_response(status)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(resp_body)))
            self.end_headers()
            self.wfile.write(resp_body)

        def do_GET(self):
            self._dispatch("GET")

        def do_POST(self):
            self._dispatch("POST")

    server = HTTPServer((host, port), Handler)
    server.serve_forever()
