# KAIRON Failure Handling & Fallback Guide

**Audience:** Integration engineers, DevOps, on-call operators  
**Applies to:** Gateway (:8080), KVS (:8088), AGE services (:8090-8099)

---

## 1. Timeout Handling

### Gateway Service Timeouts

Every upstream service call is wrapped in a configurable timeout (default: **30 seconds**).

| Env Variable | Default | Description |
|-------------|---------|-------------|
| `SERVICE_TIMEOUT_SECS` | 30 | Per-service call timeout |
| `WEBHOOK_TIMEOUT_MS` | 2000 | Webhook delivery timeout |

### Timeout Behavior by Service

| Service | On Timeout | HTTP Status | Pipeline Effect |
|---------|-----------|-------------|-----------------|
| **AIP** | Request fails | `504` | Pipeline aborted — cannot verify agent identity |
| **PRISM** | Request fails | `504` | Pipeline aborted — no detection score |
| **PCE** | Degraded continue | N/A | Pipeline continues with `provenance_score = null` |
| **NECA** | Degraded continue | N/A | Pipeline continues with `neca_score = null` |
| **CCVL** | Request fails | `504` | Pipeline aborted — cannot compute trust score |
| **VCP** | Request fails | `504` | Pipeline aborted — cannot generate proof |
| **Chrono** | Request fails | `504` | Pipeline aborted — cannot anchor audit |

### Implementation in Client Code

```python
import requests
from requests.exceptions import Timeout, ConnectionError

KAIRON_URL = "https://kairon.example.com"
TIMEOUT_SECONDS = 30

def evaluate_with_timeout(content, content_type, agent_token):
    try:
        response = requests.post(
            f"{KAIRON_URL}/v1/trust/evaluate",
            headers={"X-API-Key": API_KEY},
            files={"content": content},
            data={
                "content_type": content_type,
                "agent_token": agent_token,
            },
            timeout=TIMEOUT_SECONDS,
        )
        response.raise_for_status()
        return response.json()

    except Timeout:
        # KAIRON did not respond in time
        return fallback_decision("TIMEOUT", content_type)

    except ConnectionError:
        # KAIRON is unreachable
        return fallback_decision("UNREACHABLE", content_type)

    except requests.HTTPError as e:
        status = e.response.status_code
        if status == 429:
            return handle_rate_limit(e.response)
        elif status == 504:
            return fallback_decision("GATEWAY_TIMEOUT", content_type)
        else:
            return fallback_decision("ERROR", content_type, str(e))
```

---

## 2. Fallback Decisions

When KAIRON is unavailable, your system needs a **safe default decision**. The strategy depends on your risk tolerance.

### Strategy A: Conservative (Recommended for Government)

**Default: Block all content when KAIRON is down.**

```python
def fallback_decision(reason, content_type):
    return {
        "verdict": "HELD",
        "risk_verdict": "UNCERTAIN",
        "confidence": 0.0,
        "risk_level": "HIGH",
        "fallback": True,
        "fallback_reason": reason,
        "action": "QUEUE_FOR_MANUAL_REVIEW",
        "message": f"KAIRON unavailable ({reason}). Content held for manual review."
    }
```

**Behavior:** No content is published without verification. Trade-off: publishing latency increases during outages.

### Strategy B: Permissive (For Low-Risk Enterprise)

**Default: Allow with warning flag when KAIRON is down.**

```python
def fallback_decision(reason, content_type):
    return {
        "verdict": "UNVERIFIED",
        "risk_verdict": "UNCERTAIN",
        "confidence": 0.0,
        "risk_level": "LOW_CONFIDENCE",
        "fallback": True,
        "fallback_reason": reason,
        "action": "ALLOW_WITH_FLAG",
        "message": f"KAIRON unavailable ({reason}). Content allowed but flagged for async verification."
    }
```

**Behavior:** Content flows through; queued for retroactive KAIRON verification when service recovers.

### Strategy C: Hybrid (Recommended for Enterprise)

**Default varies by content type and risk profile.**

```python
def fallback_decision(reason, content_type):
    # High-risk content types → block
    if content_type in ("video", "audio"):
        return {
            "action": "QUEUE_FOR_MANUAL_REVIEW",
            "verdict": "HELD",
            "fallback": True,
            "fallback_reason": reason,
        }

    # Low-risk content types → allow with flag
    return {
        "action": "ALLOW_WITH_FLAG",
        "verdict": "UNVERIFIED",
        "fallback": True,
        "fallback_reason": reason,
    }
```

---

## 3. Failure States

### 3.1 Service Failure Matrix

| Failure | Detection | Impact | Automatic Recovery |
|---------|-----------|--------|-------------------|
| Gateway down | `/health` returns non-200 | All evaluations fail | K8s restarts pod |
| PRISM down | Gateway records `pipeline_error` | Pipeline aborted | PCE+NECA may still work; Gateway returns 502 |
| PCE down | Gateway logs warning | Degraded — no provenance | Pipeline continues automatically |
| NECA down | Gateway logs warning | Degraded — no entropy | Pipeline continues automatically |
| CCVL down | Gateway records `pipeline_error` | Pipeline aborted | Gateway returns 502 |
| VCP down | Gateway records `pipeline_error` | Pipeline aborted | Gateway returns 502 |
| Chrono down | Gateway records `pipeline_error` | Pipeline aborted (no audit) | Gateway returns 502 |
| KVS down | `/ready` returns 503 | Verification unavailable | Independent — no pipeline impact |

### 3.2 Degraded Mode

When **PCE** or **NECA** are unavailable, the pipeline runs in degraded mode:

```
Normal: PRISM + PCE + NECA → CCVL (3-signal fusion)
Degraded (no PCE): PRISM + NECA → CCVL (2-signal fusion, provenance_score = null)
Degraded (no NECA): PRISM + PCE → CCVL (2-signal fusion, neca_score = null)
Degraded (both): PRISM only → CCVL (1-signal, lowest confidence)
```

The response includes `provenance_score` and `neca_score` as `null` to indicate which signals were unavailable.

### 3.3 Rate Limiting

| Parameter | Default | Env Variable |
|-----------|---------|-------------|
| Requests per minute per API key | 100 | `RATE_LIMIT_RPM` |

**When rate-limited (429):**

```python
def handle_rate_limit(response):
    # Implement exponential backoff
    retry_after = int(response.headers.get("Retry-After", 60))

    return {
        "action": "RETRY_AFTER",
        "retry_after_seconds": retry_after,
        "fallback": True,
        "fallback_reason": "RATE_LIMITED",
    }
```

### 3.4 Authentication Failures

| Error | Status | Cause | Resolution |
|-------|--------|-------|------------|
| Missing API key | 401 | No `X-API-Key` header | Add header |
| Invalid API key | 401 | Key not in allowlist | Check `KAIRON_API_KEYS` env |
| Invalid agent token | 403 | AIP rejected the JWT | Refresh agent token |
| Expired agent token | 403 | JWT past expiration | Re-issue token via AIP |

---

## 4. Health Check Implementation

### Liveness Probe

```bash
# Simple health check (for load balancers / K8s)
curl -s http://gateway:8080/health
# Returns: {"status":"ok","service":"gateway","version":"0.1.0",...}
```

### Deep Health Probe

```bash
# Check all 7 internal services
curl -s http://gateway:8080/v1/health/full
# Returns: {"gateway":"ok","prism":"ok","pce":"ok","neca":"ok",
#           "aip":"ok","ccvl":"ok","vcp":"ok","chrono":"ok",
#           "overall":"healthy"}
```

### KVS Health

```bash
# KVS readiness (verifies keys are loaded)
curl -s http://kvs:8088/ready
# Returns: {"ready":true,"keys_loaded":1}
```

### Recommended Health Check Config (Kubernetes)

```yaml
livenessProbe:
  httpGet:
    path: /health
    port: 8080
  initialDelaySeconds: 5
  periodSeconds: 10
  timeoutSeconds: 3

readinessProbe:
  httpGet:
    path: /v1/health/full
    port: 8080
  initialDelaySeconds: 10
  periodSeconds: 30
  timeoutSeconds: 10
```

---

## 5. Error Recovery Patterns

### Pattern 1: Retry with Exponential Backoff

```python
import time

def evaluate_with_retry(content, content_type, agent_token, max_retries=3):
    for attempt in range(max_retries + 1):
        try:
            result = evaluate(content, content_type, agent_token)
            return result
        except (Timeout, ConnectionError):
            if attempt == max_retries:
                return fallback_decision("MAX_RETRIES_EXCEEDED", content_type)
            wait = min(2 ** attempt, 30)  # 1s, 2s, 4s ... max 30s
            time.sleep(wait)
```

### Pattern 2: Circuit Breaker

```python
class KaironCircuitBreaker:
    def __init__(self, failure_threshold=5, reset_timeout=60):
        self.failure_count = 0
        self.failure_threshold = failure_threshold
        self.reset_timeout = reset_timeout
        self.last_failure_time = 0
        self.state = "CLOSED"  # CLOSED, OPEN, HALF_OPEN

    def call(self, func, *args, **kwargs):
        if self.state == "OPEN":
            if time.time() - self.last_failure_time > self.reset_timeout:
                self.state = "HALF_OPEN"
            else:
                return fallback_decision("CIRCUIT_OPEN", "text")

        try:
            result = func(*args, **kwargs)
            if self.state == "HALF_OPEN":
                self.state = "CLOSED"
                self.failure_count = 0
            return result
        except Exception:
            self.failure_count += 1
            self.last_failure_time = time.time()
            if self.failure_count >= self.failure_threshold:
                self.state = "OPEN"
            raise
```

### Pattern 3: Async Verification Queue

When KAIRON is down, queue content for verification when service recovers:

```python
from collections import deque

verification_queue = deque()

def evaluate_or_queue(content, content_type, agent_token):
    try:
        return evaluate(content, content_type, agent_token)
    except (Timeout, ConnectionError):
        # Queue for later
        verification_queue.append({
            "content": content,
            "content_type": content_type,
            "agent_token": agent_token,
            "queued_at": datetime.utcnow().isoformat(),
        })
        return fallback_decision("QUEUED", content_type)

def drain_queue():
    """Call periodically when KAIRON is healthy."""
    while verification_queue:
        item = verification_queue.popleft()
        try:
            result = evaluate(
                item["content"],
                item["content_type"],
                item["agent_token"]
            )
            handle_retroactive_result(result, item)
        except Exception:
            verification_queue.appendleft(item)
            break
```

---

## 6. Monitoring Checklist

| Check | Frequency | Alert Threshold |
|-------|-----------|-----------------|
| Gateway `/health` | 10s | Non-200 for 30s |
| Gateway `/v1/health/full` → `overall` | 30s | `"degraded"` for 60s |
| KVS `/ready` | 30s | `ready: false` |
| Gateway error rate | 1 min | > 5% of requests |
| P99 latency | 1 min | > 2000ms |
| Rate limit hits (429s) | 5 min | > 10 per window |
| Audit chain verification failures | Daily | Any failure |
