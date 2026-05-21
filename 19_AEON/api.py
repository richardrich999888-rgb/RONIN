"""
Minimal Flask API for ÆON: mint, transfer, decay, kinetic execute.

Endpoints: POST /phi/mint, POST /phi/transfer, POST /phi/decay, POST /phi/execute.
Decay-all: POST /phi/decay-all (for cron).
"""

from __future__ import annotations

import time
from typing import Optional

from flask import Flask, jsonify, request

from aeon.erl import ERL
from aeon.protocol import (
    decay_all_phi,
    decay_phi,
    execute_kinetic_contract,
    mint_phi,
    transfer_phi,
)
from aeon.types import PhiState


def _phi_to_json(phi) -> dict:
    """Serialize Phi to JSON-safe dict."""
    return {
        "id": phi.id,
        "owner": phi.owner,
        "delta_s": phi.delta_s,
        "value": phi.value,
        "timestamp": phi.timestamp,
        "state": phi.state.value,
        "proof_ref": phi.proof_ref,
    }


def create_app(erl: Optional[ERL] = None) -> Flask:
    """Create Flask app with ERL; default in-memory ERL."""
    app = Flask(__name__)
    app.erl = erl or ERL()

    @app.route("/health", methods=["GET"])
    def health() -> tuple:
        return jsonify({"status": "ok", "protocol": "AEON"}), 200

    @app.route("/phi/mint", methods=["POST"])
    def phi_mint() -> tuple:
        body = request.get_json(silent=True) or {}
        owner = body.get("owner")
        delta_s = body.get("delta_s")
        proof_ref = body.get("proof_ref")
        if owner is None or delta_s is None:
            return jsonify({"error": "owner and delta_s required"}), 400
        try:
            delta_s = float(delta_s)
        except (TypeError, ValueError):
            return jsonify({"error": "delta_s must be a number"}), 400
        try:
            phi = mint_phi(app.erl, owner, delta_s, proof_ref=proof_ref)
            return jsonify(_phi_to_json(phi)), 201
        except ValueError as e:
            return jsonify({"error": str(e)}), 400

    @app.route("/phi/transfer", methods=["POST"])
    def phi_transfer() -> tuple:
        body = request.get_json(silent=True) or {}
        phi_id = body.get("phi_id")
        new_owner = body.get("new_owner")
        current_owner = body.get("current_owner")
        if not all([phi_id, new_owner, current_owner]):
            return jsonify({"error": "phi_id, new_owner, current_owner required"}), 400
        try:
            phi = transfer_phi(app.erl, phi_id, new_owner, current_owner)
            return jsonify(_phi_to_json(phi)), 200
        except ValueError as e:
            return jsonify({"error": str(e)}), 400

    @app.route("/phi/decay", methods=["POST"])
    def phi_decay() -> tuple:
        body = request.get_json(silent=True) or {}
        phi_id = body.get("phi_id")
        if not phi_id:
            return jsonify({"error": "phi_id required"}), 400
        try:
            phi = decay_phi(app.erl, phi_id)
            return jsonify(_phi_to_json(phi)), 200
        except ValueError as e:
            return jsonify({"error": str(e)}), 400

    @app.route("/phi/decay-all", methods=["POST"])
    def phi_decay_all() -> tuple:
        try:
            n = decay_all_phi(app.erl)
            return jsonify({"updated": n}), 200
        except Exception as e:
            return jsonify({"error": str(e)}), 500

    @app.route("/phi/execute", methods=["POST"])
    def phi_execute() -> tuple:
        body = request.get_json(silent=True) or {}
        phi_id = body.get("phi_id")
        condition_met = body.get("condition_met", False)
        threshold = body.get("threshold", 0.0)
        if not phi_id:
            return jsonify({"error": "phi_id required"}), 400
        try:
            threshold = float(threshold)
        except (TypeError, ValueError):
            threshold = 0.0
        try:
            phi = execute_kinetic_contract(
                app.erl, phi_id, condition_met, threshold, action=None
            )
            return jsonify(_phi_to_json(phi)), 200
        except ValueError as e:
            return jsonify({"error": str(e)}), 400

    @app.route("/phi/<phi_id>", methods=["GET"])
    def phi_get(phi_id: str) -> tuple:
        phi = app.erl.get(phi_id)
        if phi is None:
            return jsonify({"error": "not found"}), 404
        return jsonify(_phi_to_json(phi)), 200

    @app.route("/phi/list", methods=["GET"])
    def phi_list() -> tuple:
        owner = request.args.get("owner")
        state = request.args.get("state")
        state_enum = PhiState(state) if state in ("latent", "kinetic") else None
        items = app.erl.list_phi(owner=owner, state=state_enum)
        return jsonify([_phi_to_json(p) for p in items]), 200

    return app


def main() -> None:
    app = create_app()
    app.run(host="0.0.0.0", port=5000, debug=True)


if __name__ == "__main__":
    main()
