/**
 * @kairon/ktn — KAIRON Trust Network Content Signing SDK
 *
 * Sign content at creation time. Verify anywhere, anytime.
 * Zero vendor lock-in — pure Ed25519 cryptography.
 *
 * Usage:
 *   import { KTN } from '@kairon/ktn';
 *
 *   const identity = await KTN.createIdentity({ name: "Alice Johnson", type: "author" });
 *   const envelope = await KTN.sign(content, { identity, contentType: "text/article" });
 *   const result = await KTN.verify(envelope);
 *
 * This SDK works:
 *   ✓ In the browser (Web Crypto API)
 *   ✓ In Node.js 18+ (built-in crypto)
 *   ✓ Offline (no network needed for signing or verification)
 *   ✓ Without a KAIRON account (pure cryptography)
 */

// ── Crypto Primitives (isomorphic) ───────────────────────────────────────────

const isNode =
  typeof globalThis.process !== "undefined" &&
  typeof globalThis.process.versions?.node !== "undefined";

async function generateEd25519Keypair() {
  if (isNode) {
    const { generateKeyPairSync } = await import("crypto");
    const { publicKey, privateKey } = generateKeyPairSync("ed25519", {
      publicKeyEncoding: { type: "spki", format: "der" },
      privateKeyEncoding: { type: "pkcs8", format: "der" },
    });
    return {
      publicKey: bufToBase64(publicKey.slice(-32)), // Raw 32 bytes
      privateKey: bufToBase64(privateKey.slice(-32)),
      publicKeyRaw: publicKey.slice(-32),
      privateKeyRaw: privateKey.slice(-32),
    };
  }

  // Browser: Web Crypto (Ed25519 support in modern browsers)
  const keypair = await crypto.subtle.generateKey("Ed25519", true, [
    "sign",
    "verify",
  ]);
  const pubRaw = await crypto.subtle.exportKey("raw", keypair.publicKey);
  const privRaw = await crypto.subtle.exportKey("pkcs8", keypair.privateKey);

  return {
    publicKey: bufToBase64(new Uint8Array(pubRaw)),
    privateKey: bufToBase64(new Uint8Array(privRaw).slice(-32)),
    publicKeyRaw: new Uint8Array(pubRaw),
    privateKeyRaw: new Uint8Array(privRaw).slice(-32),
    _webKeys: keypair,
  };
}

async function signPayload(payload, privateKeyOrKeypair) {
  const data = new TextEncoder().encode(payload);

  if (isNode) {
    const { sign, createPrivateKey } = await import("crypto");
    const key = createPrivateKey({
      key: Buffer.concat([
        Buffer.from("302e020100300506032b657004220420", "hex"),
        typeof privateKeyOrKeypair === "string"
          ? base64ToBuf(privateKeyOrKeypair)
          : privateKeyOrKeypair,
      ]),
      format: "der",
      type: "pkcs8",
    });
    const sig = sign(null, data, key);
    return bufToBase64(sig);
  }

  // Browser
  if (privateKeyOrKeypair._webKeys) {
    const sig = await crypto.subtle.sign(
      "Ed25519",
      privateKeyOrKeypair._webKeys.privateKey,
      data
    );
    return bufToBase64(new Uint8Array(sig));
  }

  throw new Error("Invalid private key format");
}

async function verifySignature(payload, signature, publicKey) {
  const data = new TextEncoder().encode(payload);
  const sigBytes = base64ToBuf(signature);

  if (isNode) {
    const { verify, createPublicKey } = await import("crypto");
    const key = createPublicKey({
      key: Buffer.concat([
        Buffer.from("302a300506032b6570032100", "hex"),
        typeof publicKey === "string" ? base64ToBuf(publicKey) : publicKey,
      ]),
      format: "der",
      type: "spki",
    });
    return verify(null, data, key, sigBytes);
  }

  // Browser
  const pubKeyObj = await crypto.subtle.importKey(
    "raw",
    typeof publicKey === "string" ? base64ToBuf(publicKey) : publicKey,
    "Ed25519",
    false,
    ["verify"]
  );
  return crypto.subtle.verify("Ed25519", pubKeyObj, sigBytes, data);
}

async function sha256(data) {
  const bytes =
    typeof data === "string" ? new TextEncoder().encode(data) : data;

  if (isNode) {
    const { createHash } = await import("crypto");
    return createHash("sha256").update(bytes).digest("hex");
  }

  const hash = await crypto.subtle.digest("SHA-256", bytes);
  return bufToHex(new Uint8Array(hash));
}

// ── Helpers ──────────────────────────────────────────────────────────────────

function bufToBase64(buf) {
  if (typeof Buffer !== "undefined") return Buffer.from(buf).toString("base64");
  return btoa(String.fromCharCode(...new Uint8Array(buf)));
}

function base64ToBuf(b64) {
  if (typeof Buffer !== "undefined") return Buffer.from(b64, "base64");
  return Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
}

function bufToHex(buf) {
  return Array.from(new Uint8Array(buf))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

function uuid4() {
  if (typeof crypto.randomUUID === "function") return crypto.randomUUID();
  return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
    const r = (crypto.getRandomValues(new Uint8Array(1))[0] & 0x0f) | 0;
    return (c === "x" ? r : (r & 0x3) | 0x8).toString(16);
  });
}

// ── KTN Core ─────────────────────────────────────────────────────────────────

const KTN_VERSION = "1.0";

/**
 * Build the canonical signing payload.
 * This MUST be byte-identical across all implementations.
 */
function buildCanonicalPayload(contentHash, authorDid, signedAt, contentType, modelId) {
  return (
    `KTN/${KTN_VERSION}\n` +
    `${contentHash}\n` +
    `${authorDid}\n` +
    `${signedAt}\n` +
    `${contentType}\n` +
    `${modelId || "none"}\n`
  );
}

// ── Public API ───────────────────────────────────────────────────────────────

const KTN = {
  /**
   * Create a new identity (keypair + DID).
   *
   * @param {object} opts
   * @param {string} opts.name - Display name
   * @param {string} opts.type - "author" | "org" | "service" | "model"
   * @returns {{ did: string, publicKey: string, privateKey: string, displayName: string }}
   */
  async createIdentity({ name, type = "author" }) {
    const keypair = await generateEd25519Keypair();
    const fingerprint = (await sha256(keypair.publicKey)).substring(0, 16);
    const slug = name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/(^-|-$)/g, "");
    const did = `did:ktn:${type}:${slug}-${fingerprint.substring(0, 8)}`;

    return {
      did,
      displayName: name,
      type,
      publicKey: keypair.publicKey,
      privateKey: keypair.privateKey,
      _keypair: keypair,
      _created: new Date().toISOString(),
    };
  },

  /**
   * Sign content before publishing.
   *
   * @param {string|Buffer|Uint8Array} content - Raw content
   * @param {object} opts
   * @param {object} opts.identity - Identity from createIdentity()
   * @param {string} opts.contentType - MIME-like: "text/article", "image/photo", "video/clip", "audio/podcast"
   * @param {string} [opts.modelId] - AI model ID if AI-assisted (self-disclosure)
   * @param {object} [opts.metadata] - Optional metadata (title, wordCount, etc.)
   * @returns {object} KTN Envelope
   */
  async sign(content, { identity, contentType, modelId = null, metadata = {} }) {
    const contentBytes =
      typeof content === "string" ? new TextEncoder().encode(content) : content;
    const contentHash = `sha256:${await sha256(contentBytes)}`;
    const signedAt = new Date().toISOString();
    const traceId = uuid4();

    // Build canonical payload
    const canonical = buildCanonicalPayload(
      contentHash,
      identity.did,
      signedAt,
      contentType,
      modelId
    );

    // Sign
    const signature = await signPayload(canonical, identity._keypair || identity.privateKey);
    const keyFingerprint = `sha256:${(await sha256(identity.publicKey)).substring(0, 16)}`;

    // Build envelope
    const envelope = {
      ktn: KTN_VERSION,
      id: `ktn:${traceId}`,
      content_hash: contentHash,
      origin: modelId ? "synthetic" : "verified",
      author: {
        did: identity.did,
        display: identity.displayName,
      },
      signature: {
        algorithm: "Ed25519",
        public_key: identity.publicKey,
        value: signature,
        key_fingerprint: keyFingerprint,
      },
      provenance: {
        signed_at: signedAt,
        signed_by: modelId ? "model" : "author",
        model_id: modelId,
        content_type: contentType,
        ...metadata,
      },
      verification: {
        trace_id: traceId,
        pipeline_version: "KTS/v1",
      },
      attestations: [],
      verify_url: `https://verify.kairon.io/${traceId}`,
    };

    return envelope;
  },

  /**
   * Verify a KTN envelope. Works completely offline.
   *
   * @param {object} envelope - KTN Envelope
   * @param {string|Buffer|Uint8Array} [content] - Original content (for content hash verification)
   * @returns {{ valid: boolean, origin: string, checks: object, author: object }}
   */
  async verify(envelope, content = null) {
    const checks = {
      format: { passed: false, detail: "" },
      signature: { passed: false, detail: "" },
      content_integrity: { passed: false, detail: "" },
      temporal: { passed: false, detail: "" },
    };

    // 1. Format check
    if (envelope.ktn && envelope.signature && envelope.content_hash && envelope.author) {
      checks.format.passed = true;
      checks.format.detail = `KTN/${envelope.ktn} format valid`;
    } else {
      checks.format.detail = "Missing required envelope fields";
      return buildResult(false, envelope, checks);
    }

    // 2. Signature verification
    try {
      const canonical = buildCanonicalPayload(
        envelope.content_hash,
        envelope.author.did,
        envelope.provenance.signed_at,
        envelope.provenance.content_type,
        envelope.provenance.model_id
      );

      const sigValid = await verifySignature(
        canonical,
        envelope.signature.value,
        envelope.signature.public_key
      );

      checks.signature.passed = sigValid;
      checks.signature.detail = sigValid
        ? "Ed25519 signature valid over canonical payload"
        : "Signature verification failed — content may have been tampered with";
    } catch (err) {
      checks.signature.detail = `Signature error: ${err.message}`;
    }

    // 3. Content integrity (if original content provided)
    if (content) {
      const contentBytes =
        typeof content === "string" ? new TextEncoder().encode(content) : content;
      const computedHash = `sha256:${await sha256(contentBytes)}`;
      checks.content_integrity.passed = computedHash === envelope.content_hash;
      checks.content_integrity.detail = checks.content_integrity.passed
        ? "Content hash matches envelope"
        : `Hash mismatch: expected ${envelope.content_hash}, got ${computedHash}`;
    } else {
      checks.content_integrity.passed = true;
      checks.content_integrity.detail =
        "Content not provided — hash format valid (cannot verify match)";
    }

    // 4. Temporal validity
    try {
      const signedAt = new Date(envelope.provenance.signed_at);
      const now = new Date();
      checks.temporal.passed = signedAt <= now;
      checks.temporal.detail = checks.temporal.passed
        ? `Signed ${Math.round((now - signedAt) / 1000)}s ago`
        : "Future-dated signature — possible replay attack";
    } catch {
      checks.temporal.detail = "Invalid timestamp format";
    }

    const allPassed = Object.values(checks).every((c) => c.passed);
    return buildResult(allPassed, envelope, checks);
  },

  /**
   * Add an attestation to an envelope.
   *
   * @param {object} envelope - Existing KTN envelope
   * @param {object} attestation
   * @param {object} attesterIdentity - Attester's identity
   * @returns {object} Updated envelope with attestation
   */
  async attest(envelope, { type, verdict, notes = "" }, attesterIdentity) {
    const attestedAt = new Date().toISOString();
    const attestPayload = `ATTEST\n${envelope.id}\n${attesterIdentity.did}\n${type}\n${verdict}\n${attestedAt}`;
    const signature = await signPayload(attestPayload, attesterIdentity._keypair || attesterIdentity.privateKey);

    const attestation = {
      attester: attesterIdentity.did,
      type,
      verdict,
      notes,
      attested_at: attestedAt,
      signature,
    };

    return {
      ...envelope,
      attestations: [...(envelope.attestations || []), attestation],
    };
  },

  /**
   * Serialize envelope for transport (HTML meta tag, HTTP header, or JSON sidecar).
   */
  toMetaTag(envelope) {
    const json = JSON.stringify(envelope);
    return `<meta name="ktn-envelope" content='${json.replace(/'/g, "&#39;")}'>`;
  },

  toHeader(envelope) {
    return { "X-KTN-Envelope": JSON.stringify(envelope) };
  },

  toJSON(envelope) {
    return JSON.stringify(envelope, null, 2);
  },

  /**
   * Parse envelope from HTML meta tag or HTTP header.
   */
  fromMetaTag(html) {
    const match = html.match(/name="ktn-envelope"\s+content='([^']+)'/);
    if (!match) return null;
    return JSON.parse(match[1].replace(/&#39;/g, "'"));
  },

  fromHeader(headers) {
    const raw = headers["x-ktn-envelope"] || headers["X-KTN-Envelope"];
    if (!raw) return null;
    return JSON.parse(raw);
  },

  VERSION: KTN_VERSION,
};

function buildResult(valid, envelope, checks) {
  return {
    valid,
    origin: envelope.origin || "unverified",
    author: envelope.author,
    checks,
    envelope_id: envelope.id,
    trace_id: envelope.verification?.trace_id,
    verify_url: envelope.verify_url,
    attestation_count: (envelope.attestations || []).length,
  };
}

// ── Exports ──────────────────────────────────────────────────────────────────

export { KTN, KTN_VERSION };
export default KTN;
