/**
 * KAIRON Node.js SDK — Integration Example
 *
 * Prerequisites:
 *     npm install node-fetch@3 form-data
 *     (or use built-in fetch in Node 18+)
 *
 * Usage:
 *     node node_example.js
 *
 * This example demonstrates:
 *   1. Evaluating content via POST /v1/trust/evaluate
 *   2. Making trust decisions based on the response
 *   3. Independent verification via KVS POST /v1/verify
 *   4. Webhook signature verification
 *   5. Error handling with circuit breaker pattern
 */

import { createReadStream, readFileSync } from "fs";
import { createHmac } from "crypto";

// ── Configuration ────────────────────────────────────────────────────────────

const CONFIG = {
  gatewayUrl: process.env.KAIRON_GATEWAY_URL || "http://localhost:8080",
  kvsUrl: process.env.KAIRON_KVS_URL || "http://localhost:8088",
  apiKey: process.env.KAIRON_API_KEY || "kairon-dev-key",
  timeoutMs: 30000,
  maxRetries: 3,
  webhookSecret:
    process.env.KAIRON_WEBHOOK_SECRET || "kairon-webhook-dev-secret",
};

// ── 1. Evaluate Content ──────────────────────────────────────────────────────

/**
 * Submit content to the KAIRON Trust Pipeline for evaluation.
 *
 * @param {Buffer|string} content - Raw content bytes or text string
 * @param {string} contentType - "text" | "image" | "video" | "audio"
 * @param {string} agentToken - AIP-issued JWT
 * @param {object} [options] - Optional: ktsMode, webhookUrl, policyOverride
 * @returns {Promise<object>} KAIRON TrustResponse
 */
async function evaluateContent(content, contentType, agentToken, options = {}) {
  const formData = new FormData();

  // Content can be Buffer or string
  const blob = new Blob([content]);
  formData.append("content", blob, "content");
  formData.append("content_type", contentType);
  formData.append("agent_token", agentToken);
  formData.append("kts_mode", String(options.ktsMode ?? true));

  if (options.webhookUrl) {
    formData.append("webhook_url", options.webhookUrl);
  }
  if (options.policyOverride) {
    formData.append("policy_override", JSON.stringify(options.policyOverride));
  }
  if (options.clientId) {
    // Client ID goes in header, not form data
  }

  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), CONFIG.timeoutMs);

  try {
    const headers = {
      "X-API-Key": CONFIG.apiKey,
    };
    if (options.clientId) {
      headers["X-Kairon-Client-Id"] = options.clientId;
    }

    const response = await fetch(
      `${CONFIG.gatewayUrl}/v1/trust/evaluate`,
      {
        method: "POST",
        headers,
        body: formData,
        signal: controller.signal,
      }
    );

    if (!response.ok) {
      const body = await response.text();
      throw new KaironError(response.status, body);
    }

    return await response.json();
  } finally {
    clearTimeout(timeout);
  }
}

// ── 2. Trust Decision Logic ──────────────────────────────────────────────────

/**
 * Decide what action to take based on KAIRON's evaluation.
 *
 * @param {object} result - KAIRON TrustResponse
 * @returns {{ action: string, reason: string }}
 */
function makeDecision(result) {
  const verdict = result.risk_verdict || "UNCERTAIN";
  const confidence = result.confidence || 0;
  const trustScore = result.trust_score || 0.5;

  // High-confidence AI detection → BLOCK
  if (verdict === "AI" && confidence > 0.7) {
    return {
      action: "BLOCK",
      reason: `AI-generated content (confidence: ${(confidence * 100).toFixed(1)}%)`,
      details: result.decision_basis || [],
    };
  }

  // Uncertain → ESCALATE
  if (verdict === "UNCERTAIN" || confidence < 0.5) {
    return {
      action: "ESCALATE",
      reason: `Uncertain verdict (confidence: ${(confidence * 100).toFixed(1)}%)`,
      traceId: result.trace_id,
    };
  }

  // Human → ALLOW
  return {
    action: "ALLOW",
    reason: `Verified human content (trust: ${trustScore.toFixed(4)})`,
    ktsProof: result.kts || null,
  };
}

// ── 3. Independent Verification via KVS ──────────────────────────────────────

/**
 * Verify a KTS v1 artifact independently via KVS.
 * No KAIRON auth required — just the artifact and public key.
 *
 * @param {object} ktsArtifact - The "kts" field from an evaluation response
 * @returns {Promise<object>} KVS VerifyResponse
 */
async function verifyArtifact(ktsArtifact) {
  const response = await fetch(`${CONFIG.kvsUrl}/v1/verify`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(ktsArtifact),
  });

  if (!response.ok) {
    throw new KaironError(response.status, await response.text());
  }

  return response.json();
}

// ── 4. Webhook Signature Verification ────────────────────────────────────────

/**
 * Verify KAIRON webhook callback signature (HMAC-SHA256).
 *
 * @param {string} body - Raw request body
 * @param {string} timestamp - X-Kairon-Webhook-Timestamp header
 * @param {string} signature - X-Kairon-Webhook-Signature header
 * @returns {boolean}
 */
function verifyWebhookSignature(body, timestamp, signature) {
  const payload = `${timestamp}.${body}`;
  const expected = createHmac("sha256", CONFIG.webhookSecret)
    .update(payload)
    .digest("hex");
  return expected === signature;
}

/**
 * Express/Fastify webhook handler example.
 *
 * @example
 * app.post('/kairon/webhook', handleWebhook);
 */
function handleWebhook(req, res) {
  const body =
    typeof req.body === "string" ? req.body : JSON.stringify(req.body);
  const timestamp = req.headers["x-kairon-webhook-timestamp"];
  const signature = req.headers["x-kairon-webhook-signature"];

  if (!verifyWebhookSignature(body, timestamp, signature)) {
    return res.status(401).json({ error: "invalid webhook signature" });
  }

  const result = typeof req.body === "string" ? JSON.parse(req.body) : req.body;
  const decision = makeDecision(result);

  console.log(`Webhook received: ${decision.action} — ${decision.reason}`);

  // Route decision to your business logic
  switch (decision.action) {
    case "ALLOW":
      // publishContent(result.request_id, decision.ktsProof);
      break;
    case "BLOCK":
      // blockContent(result.request_id, decision.details);
      break;
    case "ESCALATE":
      // queueForReview(result.request_id, decision.traceId);
      break;
  }

  res.status(200).json({ received: true });
}

// ── 5. Circuit Breaker ───────────────────────────────────────────────────────

class CircuitBreaker {
  constructor({ failureThreshold = 5, resetTimeoutMs = 60000 } = {}) {
    this.failureThreshold = failureThreshold;
    this.resetTimeoutMs = resetTimeoutMs;
    this.failureCount = 0;
    this.lastFailureTime = 0;
    this.state = "CLOSED"; // CLOSED, OPEN, HALF_OPEN
  }

  async call(fn) {
    if (this.state === "OPEN") {
      if (Date.now() - this.lastFailureTime > this.resetTimeoutMs) {
        this.state = "HALF_OPEN";
      } else {
        throw new Error("Circuit breaker is OPEN — KAIRON unavailable");
      }
    }

    try {
      const result = await fn();
      if (this.state === "HALF_OPEN") {
        this.state = "CLOSED";
        this.failureCount = 0;
      }
      return result;
    } catch (err) {
      this.failureCount++;
      this.lastFailureTime = Date.now();
      if (this.failureCount >= this.failureThreshold) {
        this.state = "OPEN";
        console.warn(
          `Circuit breaker OPEN after ${this.failureCount} failures`
        );
      }
      throw err;
    }
  }
}

// ── 6. Evaluate with Retry + Circuit Breaker ─────────────────────────────────

const breaker = new CircuitBreaker();

/**
 * Evaluate content with retry, circuit breaker, and fallback.
 *
 * @param {Buffer|string} content
 * @param {string} contentType
 * @param {string} agentToken
 * @returns {Promise<{ result: object, decision: object }>}
 */
async function evaluateWithFallback(content, contentType, agentToken) {
  for (let attempt = 0; attempt <= CONFIG.maxRetries; attempt++) {
    try {
      const result = await breaker.call(() =>
        evaluateContent(content, contentType, agentToken)
      );
      const decision = makeDecision(result);
      return { result, decision };
    } catch (err) {
      if (err instanceof KaironError && err.status === 429) {
        console.warn("Rate limited — waiting 60s");
        await sleep(60000);
        continue;
      }

      console.warn(
        `Attempt ${attempt + 1}/${CONFIG.maxRetries + 1} failed: ${err.message}`
      );

      if (attempt < CONFIG.maxRetries) {
        const wait = Math.min(2 ** attempt * 1000, 30000);
        await sleep(wait);
      }
    }
  }

  // Fallback decision
  console.warn("FALLBACK — KAIRON unavailable, holding for manual review");
  return {
    result: {
      verdict: "HELD",
      risk_verdict: "UNCERTAIN",
      confidence: 0,
      fallback: true,
    },
    decision: {
      action: "ESCALATE",
      reason: "KAIRON unavailable — content held for manual review",
    },
  };
}

// ── Helpers ──────────────────────────────────────────────────────────────────

class KaironError extends Error {
  constructor(status, body) {
    super(`KAIRON HTTP ${status}: ${body}`);
    this.status = status;
    this.body = body;
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// ── Health Check ─────────────────────────────────────────────────────────────

async function checkHealth() {
  const response = await fetch(`${CONFIG.gatewayUrl}/v1/health/full`);
  return response.json();
}

// ── Main Demo ────────────────────────────────────────────────────────────────

async function main() {
  console.log("=".repeat(70));
  console.log("KAIRON Node.js SDK — Integration Demo");
  console.log("=".repeat(70));

  // Health check
  console.log("\n📡 Checking KAIRON health...");
  try {
    const health = await checkHealth();
    console.log(`   Gateway: ${health.gateway}`);
    console.log(`   Overall: ${health.overall}`);
  } catch (e) {
    console.log(`   ⚠️  Health check failed: ${e.message}`);
    console.log("   (Expected if KAIRON is not running locally)");
  }

  // Evaluate sample content
  console.log("\n" + "-".repeat(70));
  console.log("📝 Evaluating sample text content...");
  console.log("-".repeat(70));

  const sampleText = `
    The quantum fluctuations in the early universe seeded the formation
    of large-scale structure through gravitational instability. These
    primordial perturbations, characterized by a nearly scale-invariant
    power spectrum, evolved through the epochs of radiation domination,
    matter domination, and dark energy domination to produce the cosmic
    web we observe today.
  `;

  const agentToken =
    "eyJhbGciOiJFZDI1NTE5IiwidHlwIjoiSldUIn0.eyJzdWIiOiJhZ2VudC0wMDciLCJqdGkiOiJkZW1vLXRva2VuLTAwMSIsImV4cCI6MTk5OTk5OTk5OX0.demo_signature";

  const { result, decision } = await evaluateWithFallback(
    sampleText,
    "text",
    agentToken
  );

  console.log(`\n📊 Decision: ${decision.action}`);
  console.log(`   Reason: ${decision.reason}`);
  console.log(`   Risk Verdict: ${result.risk_verdict || "N/A"}`);
  console.log(
    `   Confidence: ${((result.confidence || 0) * 100).toFixed(1)}%`
  );
  console.log(`   Trust Score: ${(result.trust_score || 0).toFixed(4)}`);
  console.log(`   Latency: ${result.latency_ms || "N/A"}ms`);

  // KTS verification
  if (result.kts) {
    console.log("\n🔐 Verifying KTS v1 artifact via KVS...");
    try {
      const verification = await verifyArtifact(result.kts);
      console.log(`   Verified: ${verification.verified}`);
      if (verification.checks) {
        for (const [name, detail] of Object.entries(verification.checks)) {
          const icon = detail.passed ? "✅" : "❌";
          console.log(`   ${icon} ${name}`);
        }
      }
    } catch (e) {
      console.log(`   ⚠️  KVS verification failed: ${e.message}`);
    }
  }

  console.log("\n" + "=".repeat(70));
  console.log("Demo complete.");
  console.log("=".repeat(70));
}

// Export for use as module
export {
  evaluateContent,
  makeDecision,
  verifyArtifact,
  verifyWebhookSignature,
  handleWebhook,
  evaluateWithFallback,
  checkHealth,
  CircuitBreaker,
  CONFIG,
};

// Run demo
main().catch(console.error);
