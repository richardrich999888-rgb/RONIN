# KAIRON API Reference

**Version:** KTS/v1  
**Base URL:** `https://api.kairon.io` (or your self-hosted Gateway)  
**Default Port:** `8080` (Gateway), `8088` (KVS)  
**Authentication:** API key via `X-API-Key` header  
**Rate Limit:** 100 requests/min per API key (configurable via `RATE_LIMIT_RPM`)

---

## Table of Contents

1. [POST /v1/trust/evaluate](#1-post-v1trustevaluate)
2. [POST /v1/verify](#2-post-v1verify)
3. [GET /v1/audit/{trace_id}](#3-get-v1audittrace_id)
4. [GET /v1/audit/{trace_id}/verify](#4-get-v1audittrace_idverify)
5. [GET /v1/audit/{trace_id}/export](#5-get-v1audittrace_idexport)
6. [GET /health](#6-get-health)
7. [GET /v1/health/full](#7-get-v1healthfull)
8. [Error Codes](#error-codes)
9. [Edge Cases](#edge-cases)

---

## 1. POST /v1/trust/evaluate

**The primary KAIRON endpoint.** Submits content for full trust pipeline evaluation. The Gateway orchestrates 7 internal services (AIP → PRISM + PCE + NECA → CCVL → VCP → Chrono) and returns a deterministic trust verdict with cryptographic proof.

### Request

**Content-Type:** `multipart/form-data`

**Headers:**

| Header | Required | Description |
|--------|----------|-------------|
| `X-API-Key` | ✅ | Your KAIRON API key |
| `X-Kairon-Client-Id` | Optional | Client identifier for per-client policy overrides |

**Form Fields:**

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `content` | binary | ✅ | Raw content bytes (image, video, text, or audio file) |
| `content_type` | string | ✅ | One of: `image`, `video`, `text`, `audio` |
| `agent_token` | string | ✅ | AIP-issued JWT identifying the submitting agent |
| `signature` | string | Optional | Digital signature for provenance verification (PCE) |
| `public_key` | string | Optional | Public key corresponding to the signature |
| `signer_id` | string | Optional | Identifier of the content signer |
| `c2pa_manifest` | string | Optional | C2PA manifest JSON for content provenance |
| `source_url` | string | Optional | Original source URL of the content |
| `claimed_timestamp` | string | Optional | Claimed creation timestamp (ISO 8601) |
| `exif_timestamp` | string | Optional | EXIF metadata timestamp |
| `delegation_id` | string | Optional | NM-A4 delegation binding ID |
| `delegatee_id` | string | Optional | NM-A4 delegatee agent ID |
| `kts_mode` | bool | Optional | Enable KTS v1 payload (default: `true`) |
| `legacy_mode` | bool | Optional | Enable legacy response format (default: `false`) |
| `policy_override` | JSON string | Optional | Dynamic policy override (see Policy section) |
| `webhook_url` | string | Optional | Callback URL for async result delivery |
| `webhook_retries` | int | Optional | Max webhook retries (default: 3) |

### Response (200 OK)

```json
{
  "request_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "trust_score": 0.23,
  "verdict": "Rejected",
  "components": {
    "prism_score": 0.87,
    "aip_verified": true,
    "ccvl_score": 0.23,
    "vcp_content_hash": "sha3-256-hex-string-64-chars",
    "vcp_transaction_hash": "sha3-256-hex-string-64-chars"
  },
  "trace_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "transaction_proof_hash": "sha3-256-hex-string-64-chars",
  "content_classification_hash": "sha3-256-hex-string-64-chars",
  "audit_log_ref": "http://chrono:8084/v1/trace/f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "evaluated_at": "2026-04-01T10:15:30Z",
  "latency_ms": 342,
  "risk_verdict": "AI",
  "confidence": 0.54,
  "risk_level": "HIGH",
  "explanation": "High AI probability detected via multi-signal fusion",
  "signals": {
    "entropy_score": 0.12,
    "sentence_variance": 0.08,
    "repetition_score": 0.67,
    "structure_score": 0.45
  },
  "provenance_score": 0.50,
  "decision_basis": [
    "PRISM detection score 0.87 exceeds AI threshold",
    "Low entropy variance indicates synthetic generation",
    "High repetition score consistent with LLM output"
  ],
  "evidence": {
    "provenance": "No provenance metadata provided",
    "entropy": "Token entropy 4.2 bits — below human baseline 5.8",
    "statistical": "PRISM ensemble confidence 87% AI-generated",
    "consensus": "CCVL fusion: 3/3 signals agree on AI origin"
  },
  "explainability_trace": [
    "AIP: agent verified (agent-007)",
    "PRISM: detection score 0.87 (torch backend, 120ms)",
    "PCE: no provenance metadata supplied",
    "NECA: entropy analysis score 0.82 (AI-like)",
    "CCVL: fusion score 0.23 — verdict AI_GENERATED",
    "VCP: proof generated — content_hash + transaction_hash anchored",
    "Policy: default policy applied — no override, no safety bias",
    "EEE: 3 decision basis reasons generated"
  ],
  "score_signals": {
    "prism_score": 0.87,
    "neca_score": 0.82,
    "provenance_score": 0.50
  },
  "proof": {
    "trace_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
    "proof_hash": "sha3-256-hex-string-64-chars",
    "reproducible": true
  },
  "kts": {
    "version": "KTS/v1",
    "decision": {
      "trust_score": 0.23,
      "verdict": "AI",
      "confidence": 0.54,
      "risk_level": "HIGH"
    },
    "explainability": {
      "decision_basis": ["..."],
      "evidence_block": {
        "provenance": "...",
        "entropy": "...",
        "statistical": "...",
        "consensus": "..."
      },
      "signals": {
        "prism_score": 0.87,
        "neca_score": 0.82,
        "provenance_score": 0.50,
        "entropy_score": 0.12,
        "repetition_score": 0.67,
        "structure_score": 0.45
      }
    },
    "provenance": {
      "source_type": "text",
      "metadata_score": 0.50,
      "flags": {
        "c2pa": false,
        "signature": false,
        "timestamp": false
      }
    },
    "identity": {
      "issuer": "agent-007",
      "delegation_chain": [],
      "token_fingerprint": "sha256-first-8-chars"
    },
    "proof": {
      "content_hash": "sha256-hex-64-chars",
      "decision_hash": "sha256-hex-64-chars",
      "proof_hash": "sha256-hex-64-chars",
      "signature": "base64-ed25519-signature",
      "public_key": "base64-ed25519-public-key-32bytes",
      "key_fingerprint": "sha256-of-public-key"
    },
    "audit": {
      "trace_id": "uuid-v4",
      "timestamp": "2026-04-01T10:15:30Z",
      "chain_position": 3,
      "entry_hash": "sha256-hex-64-chars",
      "audit_log_ref": "http://chrono:8084/v1/trace/..."
    },
    "policy": {
      "policies_applied": ["default"],
      "safety_bias_triggered": false,
      "override_reason": null
    }
  },
  "response_mode": "kts"
}
```

### Response Field Reference

| Field | Type | Description |
|-------|------|-------------|
| `request_id` | UUID | Unique identifier for this evaluation request |
| `trust_score` | float [0, 1] | Composite trust score. Higher = more trustworthy (human) |
| `verdict` | enum | `Trusted` (≥0.70), `Suspect` (≥0.40), `Rejected` (<0.40) |
| `risk_verdict` | string | Tri-state: `"AI"`, `"HUMAN"`, or `"UNCERTAIN"` |
| `confidence` | float [0, 1] | Decision confidence. `abs(trust_score - 0.5) × 2` |
| `risk_level` | string | `"LOW"`, `"MEDIUM"`, `"HIGH"`, or `"LOW_CONFIDENCE"` |
| `trace_id` | UUID | Chrono audit trail identifier — use to retrieve full audit log |
| `latency_ms` | int | End-to-end pipeline latency in milliseconds |
| `proof.reproducible` | bool | Always `true` — same input produces same proof hashes |
| `kts` | object | Full KTS v1 payload with Ed25519 signature (independently verifiable) |

### Verdict Decision Table

| trust_score | verdict | risk_verdict | recommended_action |
|-------------|---------|--------------|-------------------|
| ≥ 0.80 | Trusted | HUMAN | Allow |
| 0.55–0.79 | Trusted | HUMAN / UNCERTAIN | Allow with logging |
| 0.40–0.54 | Suspect | UNCERTAIN | Escalate for review |
| 0.35–0.39 | Rejected | AI | Block + review |
| < 0.35 | Rejected | AI | Block immediately |

---

## 2. POST /v1/verify

**KVS endpoint.** Independently verify a KTS v1 artifact using only the issuer's public key. No KAIRON infrastructure or authentication required.

**Base URL:** KVS service (default port `8088`)

### Request

**Content-Type:** `application/json`

The request body is the complete `kts` object from a `/v1/trust/evaluate` response. POST it directly — no wrapping required.

```json
{
  "version": "KTS/v1",
  "decision": { ... },
  "explainability": { ... },
  "provenance": { ... },
  "identity": { ... },
  "proof": {
    "content_hash": "sha256-hex-64-chars",
    "decision_hash": "sha256-hex-64-chars",
    "proof_hash": "sha256-hex-64-chars",
    "signature": "base64-ed25519-signature",
    "public_key": "base64-ed25519-public-key",
    "key_fingerprint": "sha256-of-public-key"
  },
  "audit": {
    "trace_id": "uuid-v4",
    "timestamp": "2026-04-01T10:15:30Z",
    "chain_position": 3,
    "entry_hash": "sha256-hex-64-chars"
  },
  "policy": { ... }
}
```

### Response (200 OK)

```json
{
  "verified": true,
  "verification_id": "c7d8e9f0-1234-5678-abcd-0123456789ab",
  "checks": {
    "signature_valid": {
      "passed": true,
      "key_id": "kairon-prod-2026-01",
      "detail": "Ed25519 signature verified against canonical payload"
    },
    "proof_hash_valid": {
      "passed": true,
      "detail": "SHA-256 proof chain intact"
    },
    "decision_hash_valid": {
      "passed": true,
      "detail": "Decision hash matches recomputed value"
    },
    "temporal_valid": {
      "passed": true,
      "detail": "Timestamp 2026-04-01T10:15:30Z is in the past"
    },
    "content_hash_format": {
      "passed": true,
      "detail": "64-character lowercase hex SHA-256"
    }
  },
  "verification_us": 127
}
```

### Verification Checks Explained

| Check | What It Validates | Failure Means |
|-------|-------------------|---------------|
| `signature_valid` | Ed25519 signature over canonical payload | Artifact was tampered with or signed by unknown key |
| `proof_hash_valid` | SHA-256 chain: `H(prev_proof ∥ trace_id ∥ ...)` | Proof chain was broken — data integrity compromised |
| `decision_hash_valid` | SHA-256 of verdict + trust_score + agent_id | Decision fields were modified after signing |
| `temporal_valid` | `issued_at ≤ now` | Future-dated artifact — possible replay attack |
| `content_hash_format` | 64-char lowercase hex string | Malformed content hash — not a valid SHA-256 digest |

---

## 3. GET /v1/audit/{trace_id}

Retrieve the full audit trail for a specific evaluation. Proxies to Chrono.

### Response (200 OK)

Returns the complete ordered audit log with all pipeline events, entry hashes, and timestamps.

---

## 4. GET /v1/audit/{trace_id}/verify

Verify the integrity of an audit trail's hash chain. Proxies to Chrono.

### Response (200 OK)

Returns chain verification status — confirms no entries were added, removed, or modified.

---

## 5. GET /v1/audit/{trace_id}/export

Export a signed, self-contained audit package. Proxies to Chrono.

### Response (200 OK)

Returns a signed JSON document containing the complete audit trail with cryptographic proof of integrity.

---

## 6. GET /health

Basic service health check.

```json
{
  "status": "ok",
  "service": "gateway",
  "version": "0.1.0",
  "pipeline": {
    "aip_url": "http://aip:8081",
    "ccvl_url": "http://ccvl:8082",
    "vcp_url": "http://vcp:8083",
    "chrono_url": "http://chrono:8084",
    "prism_url": "http://prism:8085",
    "pce_url": "http://pce:8086",
    "neca_url": "http://neca:8087"
  }
}
```

---

## 7. GET /v1/health/full

Deep health probe — checks all 7 internal services concurrently (5s timeout each).

```json
{
  "gateway": "ok",
  "prism": "ok",
  "pce": "ok",
  "neca": "ok",
  "aip": "ok",
  "ccvl": "ok",
  "vcp": "ok",
  "chrono": "ok",
  "overall": "healthy"
}
```

`overall` is `"healthy"` when all services respond, `"degraded"` otherwise.

---

## Error Codes

| HTTP Status | Error | Cause |
|-------------|-------|-------|
| `400` | Bad Request | Missing required field (`content`, `content_type`, `agent_token`), invalid `content_type`, malformed multipart body, invalid `policy_override` JSON |
| `401` | Unauthorized | Missing or invalid `X-API-Key` header |
| `403` | Forbidden | Agent token rejected by AIP (expired, revoked, or invalid) |
| `429` | Too Many Requests | Rate limit exceeded (100 req/min per key) |
| `502` | Bad Gateway | Upstream service returned an error |
| `504` | Gateway Timeout | Upstream service did not respond within 30s |

### Error Response Format

All errors return:

```json
{
  "error": "human-readable error message"
}
```

---

## Edge Cases

### 1. Missing Provenance Metadata

If no PCE metadata fields are provided (`signature`, `public_key`, `c2pa_manifest`, etc.), the pipeline continues with `provenance_score = 0.5` (neutral). CCVL uses only PRISM and NECA signals.

### 2. Text Content Only

Risk signals (`entropy_score`, `sentence_variance`, `repetition_score`, `structure_score`) are only populated for `content_type = "text"`. For image/video/audio, the `signals` field is `null`.

### 3. NECA Unavailable

If the NECA entropy service is down, the pipeline continues without entropy signals. `neca_score` will be `null` in the response. CCVL weights are adjusted automatically.

### 4. Empty Content

Zero-byte content is accepted but will produce low-confidence results. PRISM will return `insufficient_data = true`.

### 5. Duplicate Content

Submitting the same content multiple times produces different `request_id`, `trace_id`, and `transaction_proof_hash` values (each evaluation is unique). The `content_classification_hash` will be identical (deterministic).

### 6. Webhook Delivery

When `webhook_url` is provided, the full response is also delivered asynchronously via POST with HMAC-SHA256 signature in `X-Kairon-Webhook-Signature` header. Retry schedule: 250ms → 500ms → 1000ms.

### 7. Maximum Body Size

Default: 100 MiB. Requests exceeding this limit receive a `413 Payload Too Large` error.

### 8. KTS v1 Artifact Verification (Offline)

Any KTS v1 artifact can be verified completely offline using the standalone Python script `tools/verify_offline.py` — requires only the artifact JSON and the issuer's public key hex. No network connectivity or KAIRON services needed.

```bash
python3 tools/verify_offline.py artifact.json --pubkey-hex <64-char-hex>
# Exit codes: 0 = verified, 1 = failed, 2 = usage error
```
