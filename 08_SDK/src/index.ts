/**
 * KAIRON Trust Pipeline — TypeScript SDK (KTS v1)
 */

import { createHash, createHmac, createPublicKey, verify as verifySig } from "crypto";

export type ContentType = "text" | "image" | "video" | "audio";
export type KtsVerdict = "AI" | "HUMAN" | "UNCERTAIN";

export interface EvaluateContentRequest {
  content: string | Uint8Array;
  contentType: ContentType;
  agentToken: string;
  apiKey: string;
  legacyMode?: boolean;
  ktsMode?: boolean;
  metadata?: Record<string, string>;
  webhookUrl?: string;
  webhookRetries?: number;
}

export interface KtsResponse {
  version: string;
  decision: {
    trust_score: number;
    verdict: KtsVerdict;
    confidence: number;
    risk_level: string;
  };
  explainability: {
    decision_basis: string[];
    evidence_block: {
      provenance: string;
      entropy: string;
      statistical: string;
      consensus: string;
    };
    signals: {
      prism_score: number;
      neca_score?: number;
      provenance_score?: number;
      entropy_score?: number;
      repetition_score?: number;
      structure_score?: number;
    };
  };
  provenance: {
    source_type: string;
    metadata_score: number;
    flags: {
      c2pa: boolean;
      signature: boolean;
      timestamp: boolean;
    };
  };
  identity: {
    issuer: string;
    delegation_chain: string[];
    token_fingerprint: string;
  };
  proof: {
    content_hash: string;
    decision_hash: string;
    proof_hash: string;
    signature: string;
    public_key: string;
    key_fingerprint: string;
  };
  audit: {
    trace_id: string;
    timestamp: string;
    chain_position: number;
    entry_hash: string;
    audit_log_ref?: string;
  };
  policy: {
    policies_applied: string[];
    safety_bias_triggered: boolean;
    override_reason?: string;
  };
}

export interface VerifyCheck {
  check: string;
  valid: boolean;
  detail: string;
}

export interface VerifyReport {
  valid: boolean;
  checks: VerifyCheck[];
}

export interface VerifyOptions {
  chronoBaseUrl?: string;
  checkAuditChain?: boolean;
  timeoutMs?: number;
}

export interface StreamEvent {
  stage: "submitted" | "completed";
  at: string;
  response?: Record<string, unknown>;
}

export interface KaironClientOptions {
  baseUrl: string;
  timeoutMs?: number;
}

export class KaironError extends Error {
  constructor(message: string, public statusCode?: number, public body?: unknown) {
    super(message);
    this.name = "KaironError";
  }
}

export class KaironClient {
  private readonly baseUrl: string;
  private readonly timeoutMs: number;

  constructor(options: KaironClientOptions) {
    this.baseUrl = options.baseUrl.replace(/\/$/, "");
    this.timeoutMs = options.timeoutMs ?? 30_000;
  }

  async evaluateContent(request: EvaluateContentRequest): Promise<Record<string, unknown>> {
    const form = new FormData();
    const contentBytes =
      typeof request.content === "string"
        ? Buffer.from(request.content, "utf8")
        : Buffer.from(request.content);
    form.set("content", new Blob([contentBytes]), "content.bin");
    form.set("content_type", request.contentType);
    form.set("agent_token", request.agentToken);
    form.set("legacy_mode", String(request.legacyMode ?? false));
    form.set("kts_mode", String(request.ktsMode ?? true));
    if (request.webhookUrl) form.set("webhook_url", request.webhookUrl);
    if (typeof request.webhookRetries === "number") {
      form.set("webhook_retries", String(request.webhookRetries));
    }
    if (request.metadata) {
      Object.entries(request.metadata).forEach(([k, v]) => form.set(k, v));
    }

    const resp = await this.fetch("/v1/trust/evaluate", {
      method: "POST",
      headers: { "x-api-key": request.apiKey },
      body: form,
    });
    return this.parseResponse<Record<string, unknown>>(resp);
  }

  async verifyResponse(
    response: Record<string, unknown>,
    options: VerifyOptions = {}
  ): Promise<VerifyReport> {
    const checks: VerifyCheck[] = [];
    const kts = (response.kts as KtsResponse | undefined) ?? (response as unknown as KtsResponse);

    if (!kts || !kts.proof || !kts.audit || !kts.explainability) {
      return { valid: false, checks: [{ check: "schema", valid: false, detail: "Invalid KTS payload" }] };
    }
    checks.push({ check: "schema", valid: true, detail: "KTS payload parsed" });

    const decisionHash = computeDecisionHash(kts);
    checks.push({
      check: "decision_hash",
      valid: decisionHash === kts.proof.decision_hash,
      detail:
        decisionHash === kts.proof.decision_hash
          ? "decision hash matches"
          : `decision hash mismatch: expected=${decisionHash} got=${kts.proof.decision_hash}`,
    });

    const proofHash = computeProofHash(kts);
    checks.push({
      check: "proof_hash",
      valid: proofHash === kts.proof.proof_hash,
      detail:
        proofHash === kts.proof.proof_hash
          ? "proof hash matches"
          : `proof hash mismatch: expected=${proofHash} got=${kts.proof.proof_hash}`,
    });

    const pubRaw = Buffer.from(kts.proof.public_key, "base64");
    const fingerprint = sha256Hex(pubRaw);
    checks.push({
      check: "key_fingerprint",
      valid: fingerprint === kts.proof.key_fingerprint,
      detail:
        fingerprint === kts.proof.key_fingerprint
          ? "public key fingerprint matches"
          : `key fingerprint mismatch: expected=${fingerprint} got=${kts.proof.key_fingerprint}`,
    });

    try {
      const ok = verifyKtsSignature(kts);
      checks.push({
        check: "signature",
        valid: ok,
        detail: ok ? "Ed25519 signature valid" : "Signature verification failed",
      });
    } catch (err) {
      checks.push({ check: "signature", valid: false, detail: String(err) });
    }

    if (options.checkAuditChain !== false) {
      const chronoBase = inferChronoBase(kts, options.chronoBaseUrl);
      if (!chronoBase) {
        checks.push({
          check: "audit_chain",
          valid: false,
          detail: "chronoBaseUrl not provided and not inferable from audit_log_ref",
        });
      } else {
        try {
          const timeoutMs = options.timeoutMs ?? this.timeoutMs;
          const verifyResp = await this.getJson(
            `${chronoBase}/v1/trace/${encodeURIComponent(kts.audit.trace_id)}/verify`,
            timeoutMs
          );
          if (!verifyResp.valid) {
            checks.push({
              check: "audit_chain",
              valid: false,
              detail: `Chrono verify failed: ${JSON.stringify(verifyResp)}`,
            });
          } else {
            const traceResp = await this.getJson(
              `${chronoBase}/v1/trace/${encodeURIComponent(kts.audit.trace_id)}`,
              timeoutMs
            );
            const entry = (traceResp.entries ?? []).find(
              (e: Record<string, unknown>) => Number(e.sequence) === Number(kts.audit.chain_position)
            );
            if (!entry) {
              checks.push({
                check: "audit_chain",
                valid: false,
                detail: `chain_position ${kts.audit.chain_position} not found in Chrono trace`,
              });
            } else if (String(entry.entry_hash) !== String(kts.audit.entry_hash)) {
              checks.push({
                check: "audit_chain",
                valid: false,
                detail: `audit entry_hash mismatch: response=${kts.audit.entry_hash} chrono=${entry.entry_hash}`,
              });
            } else {
              checks.push({
                check: "audit_chain",
                valid: true,
                detail: "Chrono chain verified and linkage matches",
              });
            }
          }
        } catch (err) {
          checks.push({ check: "audit_chain", valid: false, detail: `Chrono verification error: ${String(err)}` });
        }
      }
    }

    checks.push({ check: "determinism_replay", valid: true, detail: "replay skipped (optional)" });
    return { valid: checks.every((c) => c.valid), checks };
  }

  async *streamEvaluation(request: EvaluateContentRequest): AsyncGenerator<StreamEvent> {
    yield { stage: "submitted", at: new Date().toISOString() };
    const response = await this.evaluateContent(request);
    yield { stage: "completed", at: new Date().toISOString(), response };
  }

  static verifyWebhookSignature(
    payload: string,
    timestamp: string,
    signatureHex: string,
    secret: string
  ): boolean {
    const mac = createHmac("sha256", secret);
    mac.update(`${timestamp}.${payload}`);
    const expected = mac.digest("hex");
    return expected === signatureHex;
  }

  private async getJson(url: string, timeoutMs: number): Promise<any> {
    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const resp = await fetch(url, { method: "GET", signal: controller.signal });
      if (!resp.ok) {
        throw new Error(`HTTP ${resp.status}`);
      }
      return await resp.json();
    } finally {
      clearTimeout(timeoutId);
    }
  }

  private async fetch(path: string, init: RequestInit): Promise<Response> {
    const url = `${this.baseUrl}${path}`;
    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), this.timeoutMs);

    try {
      return await globalThis.fetch(url, { ...init, signal: controller.signal });
    } catch (err: unknown) {
      const msg =
        err instanceof Error && err.name === "AbortError"
          ? `request to ${url} timed out after ${this.timeoutMs}ms`
          : `request to ${url} failed: ${err instanceof Error ? err.message : String(err)}`;
      throw new KaironError(msg);
    } finally {
      clearTimeout(timeoutId);
    }
  }

  private async parseResponse<T>(resp: Response): Promise<T> {
    let body: unknown;
    const contentType = resp.headers.get("content-type") ?? "";
    if (contentType.includes("application/json")) {
      body = await resp.json();
    } else {
      body = await resp.text();
    }

    if (!resp.ok) {
      const message =
        typeof body === "object" &&
        body !== null &&
        "error" in body &&
        typeof (body as { error: unknown }).error === "string"
          ? (body as { error: string }).error
          : `HTTP ${resp.status}`;
      throw new KaironError(message, resp.status, body);
    }
    return body as T;
  }
}

function inferChronoBase(kts: KtsResponse, override?: string): string | undefined {
  if (override) return override.replace(/\/$/, "");
  const ref = kts.audit.audit_log_ref;
  if (!ref) return undefined;
  const marker = "/v1/trace/";
  const idx = ref.indexOf(marker);
  return idx >= 0 ? ref.slice(0, idx).replace(/\/$/, "") : undefined;
}

function sha256Hex(v: Buffer): string {
  return createHash("sha256").update(v).digest("hex");
}

function verifyKtsSignature(kts: KtsResponse): boolean {
  const pkRaw = Buffer.from(kts.proof.public_key, "base64");
  if (pkRaw.length !== 32) throw new Error("proof.public_key must decode to 32 bytes");
  const sigRaw = Buffer.from(kts.proof.signature, "base64");
  if (sigRaw.length !== 64) throw new Error("proof.signature must decode to 64 bytes");

  const spkiPrefix = Buffer.from([
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65,
    0x70, 0x03, 0x21, 0x00,
  ]);
  const key = createPublicKey({
    key: Buffer.concat([spkiPrefix, pkRaw]),
    format: "der",
    type: "spki",
  });
  const payload = signaturePayload(kts);
  return verifySig(null, Buffer.from(payload, "utf8"), key, sigRaw);
}

function computeDecisionHash(kts: KtsResponse): string {
  const d = kts.decision;
  const e = kts.explainability;
  const s = e.signals;
  const p = kts.provenance;
  const i = kts.identity;
  const basis = e.decision_basis.join("||");
  const delegation = i.delegation_chain.join("->");
  const canonical = [
    d.trust_score.toFixed(6),
    d.verdict,
    d.confidence.toFixed(6),
    d.risk_level,
    basis,
    e.evidence_block.provenance,
    e.evidence_block.entropy,
    e.evidence_block.statistical,
    e.evidence_block.consensus,
    s.prism_score.toFixed(6),
    s.neca_score === undefined ? "NA" : s.neca_score.toFixed(6),
    s.provenance_score === undefined ? "NA" : s.provenance_score.toFixed(6),
    p.source_type,
    p.metadata_score.toFixed(6),
    p.flags.c2pa ? "1" : "0",
    p.flags.signature ? "1" : "0",
    p.flags.timestamp ? "1" : "0",
    i.issuer,
    `${i.token_fingerprint}|${delegation}`,
  ].join("|");
  return createHash("sha256").update(canonical).digest("hex");
}

function computeProofHash(kts: KtsResponse): string {
  const canonical = [
    kts.proof.content_hash,
    kts.proof.decision_hash,
    kts.audit.trace_id,
    kts.audit.timestamp,
    String(kts.audit.chain_position),
    kts.audit.entry_hash,
  ].join("|");
  return createHash("sha256").update(canonical).digest("hex");
}

function signaturePayload(kts: KtsResponse): string {
  return [
    "KTSv1",
    kts.version,
    kts.proof.content_hash,
    kts.proof.decision_hash,
    kts.proof.proof_hash,
    kts.audit.trace_id,
    String(kts.audit.chain_position),
  ].join("|");
}

export function createClientFromEnv(): KaironClient {
  const baseUrl = process.env["KAIRON_GATEWAY_URL"];
  if (!baseUrl) {
    throw new Error("KAIRON_GATEWAY_URL environment variable is not set");
  }
  const timeoutMs = process.env["KAIRON_TIMEOUT_MS"]
    ? parseInt(process.env["KAIRON_TIMEOUT_MS"], 10)
    : undefined;
  return new KaironClient({ baseUrl, timeoutMs });
}
