#!/usr/bin/env python3
"""
KAIRON Python SDK — Integration Example

Prerequisites:
    pip install requests

Usage:
    python python_example.py

This example demonstrates:
    1. Evaluating content via POST /v1/trust/evaluate
    2. Making trust decisions based on the response
    3. Independently verifying artifacts via KVS POST /v1/verify
    4. Retrieving audit trails via GET /v1/audit/{trace_id}
    5. Error handling and fallback logic
"""

import json
import sys
import time
from pathlib import Path

try:
    import requests
except ImportError:
    print("Install requests: pip install requests")
    sys.exit(1)

# ── Configuration ──────────────────────────────────────────────────────────────

KAIRON_GATEWAY_URL = "http://localhost:8080"    # Gateway
KAIRON_KVS_URL     = "http://localhost:8088"    # KVS (independent verifier)
API_KEY            = "kairon-dev-key"           # Set via KAIRON_API_KEYS env
TIMEOUT_SECONDS    = 30

# ── 1. Evaluate Content ───────────────────────────────────────────────────────

def evaluate_content(
    content: bytes,
    content_type: str,
    agent_token: str,
    *,
    kts_mode: bool = True,
    webhook_url: str | None = None,
) -> dict:
    """
    Submit content to the KAIRON Trust Pipeline for evaluation.

    Args:
        content:      Raw content bytes (text, image, video, or audio).
        content_type: One of "text", "image", "video", "audio".
        agent_token:  AIP-issued JWT for the submitting agent.
        kts_mode:     Include KTS v1 signed payload (default True).
        webhook_url:  Optional async callback URL.

    Returns:
        Full KAIRON TrustResponse dict.
    """
    form_data = {
        "content_type": content_type,
        "agent_token": agent_token,
        "kts_mode": str(kts_mode).lower(),
    }
    if webhook_url:
        form_data["webhook_url"] = webhook_url

    response = requests.post(
        f"{KAIRON_GATEWAY_URL}/v1/trust/evaluate",
        headers={"X-API-Key": API_KEY},
        files={"content": ("content", content)},
        data=form_data,
        timeout=TIMEOUT_SECONDS,
    )
    response.raise_for_status()
    return response.json()


# ── 2. Trust Decision Logic ───────────────────────────────────────────────────

def make_decision(result: dict) -> str:
    """
    Decide what action to take based on KAIRON's evaluation.

    Returns one of: "ALLOW", "BLOCK", "ESCALATE"
    """
    verdict = result.get("risk_verdict", "UNCERTAIN")
    confidence = result.get("confidence", 0.0)
    trust_score = result.get("trust_score", 0.5)

    # ── High-confidence AI detection → BLOCK ──────────────────────────────
    if verdict == "AI" and confidence > 0.7:
        print(f"  🚫 BLOCK — AI-generated content detected")
        print(f"     Confidence: {confidence:.2%}")
        print(f"     Trust Score: {trust_score:.4f}")
        if result.get("decision_basis"):
            print(f"     Reasons:")
            for reason in result["decision_basis"]:
                print(f"       • {reason}")
        return "BLOCK"

    # ── Uncertain → ESCALATE for human review ─────────────────────────────
    if verdict == "UNCERTAIN" or confidence < 0.5:
        print(f"  ⚠️  ESCALATE — Uncertain verdict, needs human review")
        print(f"     Verdict: {verdict}")
        print(f"     Confidence: {confidence:.2%}")
        print(f"     Trace ID: {result.get('trace_id', 'N/A')}")
        return "ESCALATE"

    # ── Human content → ALLOW ─────────────────────────────────────────────
    print(f"  ✅ ALLOW — Content verified as human-origin")
    print(f"     Confidence: {confidence:.2%}")
    print(f"     Trust Score: {trust_score:.4f}")
    return "ALLOW"


# ── 3. Independent Verification via KVS ───────────────────────────────────────

def verify_artifact(kts_artifact: dict) -> dict:
    """
    Independently verify a KTS v1 artifact using KVS.
    No KAIRON auth or infrastructure required — just the artifact and public key.

    Args:
        kts_artifact: The "kts" field from a KAIRON evaluation response.

    Returns:
        KVS VerifyResponse dict.
    """
    response = requests.post(
        f"{KAIRON_KVS_URL}/v1/verify",
        json=kts_artifact,
        timeout=10,
    )
    response.raise_for_status()
    return response.json()


# ── 4. Retrieve Audit Trail ───────────────────────────────────────────────────

def get_audit_trail(trace_id: str) -> dict:
    """
    Retrieve the complete audit trail for an evaluation.

    Args:
        trace_id: UUID from the evaluation response.

    Returns:
        Chrono audit trail dict.
    """
    response = requests.get(
        f"{KAIRON_GATEWAY_URL}/v1/audit/{trace_id}",
        headers={"X-API-Key": API_KEY},
        timeout=10,
    )
    response.raise_for_status()
    return response.json()


def verify_audit_chain(trace_id: str) -> dict:
    """Verify the hash chain integrity of an audit trail."""
    response = requests.get(
        f"{KAIRON_GATEWAY_URL}/v1/audit/{trace_id}/verify",
        headers={"X-API-Key": API_KEY},
        timeout=10,
    )
    response.raise_for_status()
    return response.json()


# ── 5. System Health Check ────────────────────────────────────────────────────

def check_health() -> dict:
    """Check KAIRON pipeline health (all 7 services)."""
    response = requests.get(
        f"{KAIRON_GATEWAY_URL}/v1/health/full",
        timeout=10,
    )
    response.raise_for_status()
    return response.json()


# ── 6. Fallback Logic ────────────────────────────────────────────────────────

def evaluate_with_fallback(
    content: bytes,
    content_type: str,
    agent_token: str,
    max_retries: int = 3,
) -> tuple[dict, str]:
    """
    Evaluate content with retry and fallback handling.

    Returns:
        (result_dict, decision_string)
    """
    for attempt in range(max_retries + 1):
        try:
            result = evaluate_content(content, content_type, agent_token)
            decision = make_decision(result)
            return result, decision

        except requests.exceptions.Timeout:
            print(f"  ⏱️  Timeout (attempt {attempt + 1}/{max_retries + 1})")
            if attempt < max_retries:
                wait = min(2 ** attempt, 30)
                time.sleep(wait)

        except requests.exceptions.ConnectionError:
            print(f"  🔌 Connection failed (attempt {attempt + 1}/{max_retries + 1})")
            if attempt < max_retries:
                wait = min(2 ** attempt, 30)
                time.sleep(wait)

        except requests.exceptions.HTTPError as e:
            status = e.response.status_code
            if status == 429:
                print(f"  🚦 Rate limited — waiting 60s")
                time.sleep(60)
            elif status in (502, 504):
                print(f"  🔧 Upstream error {status} — retrying")
                if attempt < max_retries:
                    time.sleep(2)
            else:
                print(f"  ❌ HTTP {status}: {e.response.text}")
                break

    # Fallback: conservative decision
    print(f"  ⚡ FALLBACK — KAIRON unavailable, holding content for manual review")
    return {
        "verdict": "HELD",
        "risk_verdict": "UNCERTAIN",
        "confidence": 0.0,
        "fallback": True,
    }, "ESCALATE"


# ── Main Demo ─────────────────────────────────────────────────────────────────

def main():
    print("=" * 70)
    print("KAIRON Python SDK — Integration Demo")
    print("=" * 70)

    # Check health
    print("\n📡 Checking KAIRON pipeline health...")
    try:
        health = check_health()
        print(f"   Gateway: {health.get('gateway', '?')}")
        print(f"   Overall: {health.get('overall', '?')}")
    except Exception as e:
        print(f"   ⚠️  Health check failed: {e}")
        print(f"   (This is expected if KAIRON is not running locally)")

    # Sample content evaluation
    print("\n" + "-" * 70)
    print("📝 Evaluating sample text content...")
    print("-" * 70)

    sample_text = b"""
    The quantum fluctuations in the early universe seeded the formation
    of large-scale structure through gravitational instability. These
    primordial perturbations, characterized by a nearly scale-invariant
    power spectrum, evolved through the epochs of radiation domination,
    matter domination, and dark energy domination to produce the cosmic
    web we observe today.
    """

    # Replace with your actual agent token
    agent_token = "eyJhbGciOiJFZDI1NTE5IiwidHlwIjoiSldUIn0.eyJzdWIiOiJhZ2VudC0wMDciLCJqdGkiOiJkZW1vLXRva2VuLTAwMSIsImV4cCI6MTk5OTk5OTk5OX0.demo_signature"

    result, decision = evaluate_with_fallback(
        content=sample_text,
        content_type="text",
        agent_token=agent_token,
    )

    print(f"\n📊 Decision: {decision}")
    print(f"   Risk Verdict: {result.get('risk_verdict', 'N/A')}")
    print(f"   Confidence: {result.get('confidence', 0):.2%}")
    print(f"   Trust Score: {result.get('trust_score', 0):.4f}")
    print(f"   Latency: {result.get('latency_ms', 'N/A')}ms")
    print(f"   Trace ID: {result.get('trace_id', 'N/A')}")

    # KTS verification
    kts = result.get("kts")
    if kts:
        print(f"\n🔐 KTS v1 proof available — verifying via KVS...")
        try:
            verify_result = verify_artifact(kts)
            print(f"   Verified: {verify_result.get('verified', False)}")
            checks = verify_result.get("checks", {})
            for check_name, check_detail in checks.items():
                status = "✅" if check_detail.get("passed") else "❌"
                print(f"   {status} {check_name}")
        except Exception as e:
            print(f"   ⚠️  KVS verification failed: {e}")

    # Audit trail
    trace_id = result.get("trace_id")
    if trace_id and not result.get("fallback"):
        print(f"\n📋 Retrieving audit trail...")
        try:
            audit = get_audit_trail(trace_id)
            print(f"   Audit entries: {json.dumps(audit, indent=2)[:500]}...")
        except Exception as e:
            print(f"   ⚠️  Audit retrieval failed: {e}")

    print("\n" + "=" * 70)
    print("Demo complete.")
    print("=" * 70)


if __name__ == "__main__":
    main()
