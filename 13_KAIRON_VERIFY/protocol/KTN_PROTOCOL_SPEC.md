# KAIRON Trust Network (KTN) — Protocol Specification

**Version:** KTN/1.0  
**Status:** Draft  
**Authors:** KAIRON Core Team  
**Date:** April 2026

---

## Abstract

The KAIRON Trust Network (KTN) is an open protocol for establishing **cryptographic provenance** of digital content. Unlike detection-based approaches (which are probabilistic and adversarial), KTN provides **deterministic origin verification** through content signing, hash-chained audit trails, and a globally queryable trust graph.

KTN is to content authenticity what **TLS is to transport security** — invisible, mandatory, everywhere.

---

## 1. Problem Statement

The internet has no native layer for answering:

> **"Who created this content, and has it been modified?"**

Current approaches fail because:

| Approach | Failure Mode |
|----------|-------------|
| AI detection models | Probabilistic, adversarial arms race, no proof |
| Watermarking | Easily stripped, requires creator cooperation |
| C2PA / Content Credentials | Voluntary, metadata-dependent, no verification network |
| Blockchain-based | Slow, expensive, no content analysis |
| Manual fact-checking | Doesn't scale, subjective |

**KTN solves this by combining:**
1. Cryptographic content signing at creation time
2. Multi-signal origin analysis at verification time
3. A global, queryable trust graph linking authors, content, and verification history

---

## 2. Protocol Overview

### 2.1 Three Primitives

KTN defines three atomic operations:

```
SIGN    — Creator signs content before publishing
VERIFY  — Anyone verifies content origin + integrity
ATTEST  — Third parties add independent attestations
```

### 2.2 Trust Flow

```
                CREATION                    DISTRIBUTION                 CONSUMPTION
                ────────                    ────────────                 ───────────

  Creator                    Publisher                     Reader
     │                          │                            │
     │  Kairon.sign(content)    │                            │
     │──────────────────────┐   │                            │
     │                      │   │                            │
     │  ┌─────────────────┐ │   │                            │
     │  │ KTN Envelope    │ │   │                            │
     │  │                 │ │   │                            │
     │  │ content_hash    │ │   │                            │
     │  │ author_did      │ │   │                            │
     │  │ signature       │ │   │                            │
     │  │ timestamp       │ │   │                            │
     │  │ model_id (opt)  │ │   │                            │
     │  └─────────────────┘ │   │                            │
     │                      │   │                            │
     │◄─────────────────────┘   │                            │
     │                          │                            │
     │  publish(content +       │                            │
     │         envelope)        │                            │
     │─────────────────────────►│                            │
     │                          │                            │
     │                          │  Content + Badge           │
     │                          │───────────────────────────►│
     │                          │                            │
     │                          │              click badge   │
     │                          │              ────────────  │
     │                          │                            │
     │                          │  ┌──────────────────────┐  │
     │                          │  │ verify.kairon.io/    │  │
     │                          │  │   {trace_id}         │  │
     │                          │  │                      │  │
     │                          │  │ Origin: Verified ✓   │  │
     │                          │  │ Author: @journalist  │  │
     │                          │  │ Signed: Ed25519 ✓    │  │
     │                          │  │ Chain: 5 entries ✓   │  │
     │                          │  │ Trust: 0.96          │  │
     │                          │  └──────────────────────┘  │
     │                          │                            │
```

### 2.3 Terminology Change

| Old (Detection Framing) | New (Provenance Framing) |
|--------------------------|--------------------------|
| "AI Detected" | **Origin: Synthetic** |
| "Human Verified" | **Origin: Verified** |
| "Uncertain" | **Origin: Unverified** |
| "Trust Score" | **Provenance Score** |
| "AI Content" | **Unsigned Content** |
| "Human Content" | **Signed Content** |

This reframing is critical: we are not _detecting AI_. We are **proving origin.**

---

## 3. KTN Envelope

Every piece of content in the KTN carries an **envelope** — a signed metadata package that travels with the content.

### 3.1 Envelope Structure

```json
{
  "ktn": "1.0",
  "id": "ktn:f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "content_hash": "sha256:e3b0c44298fc1c149afbf4c8996fb924...",
  "origin": "verified",
  "provenance_score": 0.96,
  "author": {
    "did": "did:ktn:journalist-alice-2026",
    "display": "Alice Johnson",
    "trust_score": 0.98,
    "verification_count": 1247
  },
  "signature": {
    "algorithm": "Ed25519",
    "public_key": "base64-32-bytes",
    "value": "base64-64-bytes",
    "key_fingerprint": "sha256:first-16-chars"
  },
  "provenance": {
    "signed_at": "2026-04-01T10:15:30Z",
    "signed_by": "author",
    "model_id": null,
    "tool_chain": [],
    "content_type": "text/article",
    "word_count": 847
  },
  "verification": {
    "trace_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
    "verified_at": "2026-04-01T10:15:30.342Z",
    "pipeline_version": "KTS/v1",
    "checks": {
      "signature": "pass",
      "content_integrity": "pass",
      "temporal": "pass",
      "author_reputation": "pass",
      "chain_position": 3
    }
  },
  "attestations": [
    {
      "attester": "did:ktn:reuters-factcheck",
      "type": "editorial_review",
      "verdict": "confirmed",
      "attested_at": "2026-04-01T11:00:00Z",
      "signature": "base64-ed25519-sig"
    }
  ],
  "verify_url": "https://verify.kairon.io/ktn:f47ac10b-58cc-4372"
}
```

### 3.2 Canonical Signing Payload

The signing payload is deterministic and byte-identical across all implementations:

```
PAYLOAD = UTF-8(
  "KTN/1.0\n" +
  content_hash + "\n" +
  author_did + "\n" +
  signed_at (ISO 8601) + "\n" +
  content_type + "\n" +
  model_id OR "none" + "\n"
)

SIGNATURE = Ed25519.sign(PAYLOAD, author_private_key)
```

### 3.3 Envelope Transport

The envelope can be transported as:

| Method | Use Case |
|--------|----------|
| HTTP header (`X-KTN-Envelope`) | API responses, webhooks |
| HTML meta tag (`<meta name="ktn-envelope">`) | Web pages |
| JSON sidecar (`.ktn.json`) | File-based distribution |
| Embedded in content metadata | Images (EXIF), documents (metadata) |
| Badge widget (renders proof UI) | Publisher websites |

---

## 4. KTN Identity (DID)

Every participant in KTN has a **Decentralized Identifier (DID)**.

### 4.1 DID Format

```
did:ktn:<type>:<identifier>

Examples:
  did:ktn:author:alice-johnson-2026
  did:ktn:org:reuters
  did:ktn:model:gpt-5-turbo
  did:ktn:service:kairon-gateway-prod
```

### 4.2 DID Document

```json
{
  "id": "did:ktn:author:alice-johnson-2026",
  "type": "author",
  "display_name": "Alice Johnson",
  "created": "2026-01-15T00:00:00Z",
  "public_keys": [
    {
      "id": "key-1",
      "type": "Ed25519",
      "public_key": "base64-32-bytes",
      "created": "2026-01-15T00:00:00Z",
      "revoked": false
    }
  ],
  "trust_metrics": {
    "total_verifications": 1247,
    "verified_count": 1198,
    "synthetic_count": 12,
    "unverified_count": 37,
    "trust_score": 0.98,
    "first_seen": "2026-01-15T00:00:00Z",
    "last_active": "2026-04-01T10:15:30Z"
  },
  "linked_domains": [
    {
      "domain": "reuters.com",
      "verified": true,
      "method": "dns-txt"
    }
  ]
}
```

### 4.3 Domain Verification

Authors and organizations verify domain ownership via DNS TXT record:

```
_ktn.reuters.com  TXT  "ktn=did:ktn:org:reuters;key=sha256:abc123..."
```

---

## 5. Trust Graph

The Trust Graph is KTN's **non-replicable moat**. Every verification creates edges in a global graph linking authors, content, domains, and models.

### 5.1 Graph Structure

```
                    ┌──────────────┐
                    │  Author DID  │
                    │  trust: 0.98 │
                    └──────┬───────┘
                           │ authored
                    ┌──────▼───────┐
                    │   Content    │
                    │  trace: abc  │
                    └──────┬───────┘
                           │
              ┌────────────┼────────────┐
              │            │            │
       ┌──────▼──────┐ ┌──▼──────┐ ┌──▼──────────┐
       │  Published   │ │ Attested│ │  Verified    │
       │  on domain  │ │ by org  │ │  by readers  │
       │  reuters.com│ │ AP News │ │  count: 342  │
       └─────────────┘ └─────────┘ └──────────────┘
```

### 5.2 Trust Score Computation

Author trust score is computed from verification history:

```
trust_score(author) =
  verified_count / total_verifications
  × recency_weight(last_active)
  × consistency_weight(variance)
  × attestation_bonus(attester_trust)
```

Domain trust score aggregates author scores:

```
trust_score(domain) =
  weighted_avg(author_trust_scores)
  × content_volume_weight
  × synthetic_ratio_penalty
```

### 5.3 Network Effects

| Users on KTN | Value Created |
|--------------|---------------|
| 1 publisher | Badge on one site |
| 10 publishers | Cross-reference trust signals |
| 100 publishers | Industry standard forms |
| 1,000 publishers | **Trust becomes queryable** — "Is this source reliable?" |
| 10,000+ | **Monopoly** — content without KTN envelope is suspect |

This is the **SSL adoption curve**: once critical mass hits, unverified = untrusted.

### 5.4 Trust Graph API

```
GET  /v1/graph/author/{did}           → Author trust profile
GET  /v1/graph/domain/{domain}        → Domain trust profile
GET  /v1/graph/content/{content_hash} → All verifications for content
GET  /v1/graph/stats                  → Global network statistics
POST /v1/graph/query                  → Graph traversal queries
```

---

## 6. Public Verification

### 6.1 Verification Page

Every KTN envelope has a public URL:

```
https://verify.kairon.io/{trace_id}
```

This page shows:
- Origin status (Verified / Unverified / Synthetic)
- Author identity and trust score
- Signature verification result
- Hash chain integrity
- Attestations from third parties
- Full provenance timeline
- "Verify yourself" — download raw envelope + public key

### 6.2 Verification API

```
GET  /v1/proof/{trace_id}            → Full verification proof (JSON)
POST /v1/verify                      → Verify any KTN envelope
GET  /v1/proof/{trace_id}/badge.svg  → Dynamic SVG badge for embedding
GET  /v1/proof/{trace_id}/og         → OpenGraph image for social sharing
```

### 6.3 Offline Verification

Any KTN envelope can be verified without network access:

```bash
ktn verify envelope.json --pubkey author_key.pub
# Exit 0 = verified, Exit 1 = failed
```

---

## 7. Content Signing SDK

### 7.1 JavaScript

```javascript
import { KTN } from '@kairon/ktn';

// Generate identity (once)
const identity = await KTN.createIdentity({
  name: "Alice Johnson",
  type: "author",
});
// → { did: "did:ktn:author:alice-johnson-...", privateKey, publicKey }

// Sign content before publishing
const envelope = await KTN.sign(articleText, {
  identity: identity,
  contentType: "text/article",
  metadata: {
    title: "Climate Report 2026",
    wordCount: 847,
  },
});
// → KTN Envelope with signature

// Publish with envelope
publishArticle(articleText, { ktnEnvelope: envelope });

// Anyone can verify
const result = await KTN.verify(envelope);
// → { valid: true, origin: "verified", author: { ... }, chain: "intact" }
```

### 7.2 Python

```python
from kairon_ktn import KTN, Identity

# Generate identity (once)
identity = Identity.create(
    name="Alice Johnson",
    identity_type="author",
)

# Sign content
envelope = KTN.sign(
    content=article_text,
    identity=identity,
    content_type="text/article",
)

# Verify
result = KTN.verify(envelope)
assert result.valid is True
assert result.origin == "verified"
```

### 7.3 CLI

```bash
# Generate identity
ktn identity create --name "Alice Johnson" --type author
# → Saved to ~/.ktn/identity.json

# Sign content
ktn sign article.txt --type text/article
# → Writes article.txt.ktn.json

# Verify
ktn verify article.txt.ktn.json
# ✓ Origin: Verified
# ✓ Author: did:ktn:author:alice-johnson-2026
# ✓ Signature: Ed25519 valid
# ✓ Content: SHA-256 match
```

---

## 8. Attestation Protocol

Third parties can add attestations to any KTN envelope, creating a **web of trust**:

```json
{
  "type": "ATTEST",
  "target": "ktn:f47ac10b-...",
  "attester": "did:ktn:org:reuters-factcheck",
  "attestation": {
    "type": "editorial_review",
    "verdict": "confirmed",
    "confidence": 0.95,
    "notes": "Independently verified source data"
  },
  "signature": "base64-ed25519-sig",
  "attested_at": "2026-04-01T11:00:00Z"
}
```

### Attestation Types

| Type | Meaning | Typical Attester |
|------|---------|-----------------|
| `editorial_review` | Human editor reviewed | News organization |
| `fact_check` | Facts independently verified | Fact-checking org |
| `source_confirmation` | Original source confirmed | Source organization |
| `domain_verification` | Published on verified domain | Domain owner |
| `peer_review` | Content peer-reviewed | Academic institution |
| `ai_disclosure` | AI assistance disclosed | Content creator |
| `translation` | Translated from verified original | Translation service |

---

## 9. Adoption Mechanics

### 9.1 The SSL Playbook

```
Phase 1: OPTIONAL        (where we are now)
  → Publishers add badge for credibility
  → "Verified by KAIRON" as competitive advantage

Phase 2: EXPECTED         (6-12 months)
  → Major platforms require KTN for premium content
  → Search engines factor KTN into ranking
  → Advertisers prefer KTN-verified inventory

Phase 3: MANDATORY        (12-24 months)
  → Regulation requires AI content provenance
  → EU AI Act enforcement begins
  → Unsigned content treated as unverified by default

Phase 4: INVISIBLE        (24+ months)
  → KTN built into CMSes, browsers, platforms
  → Like HTTPS — users don't think about it
  → Content without KTN = HTTP in 2026 (suspicious)
```

### 9.2 Growth Loops

```
Creator signs → Badge appears → Reader clicks →
  → Sees proof → Trusts more → Demands it elsewhere →
    → More creators sign → Network grows → Trust compounds
```

```
Publisher A adopts → Competitor B notices → B adopts too →
  → Industry standard forms → Holdouts look suspicious →
    → Regulation codifies → Mandatory
```

### 9.3 Moat Deepening

| Layer | Moat Type | Replicability |
|-------|-----------|--------------|
| Badge UI | None | Easily copied |
| Detection API | Low | Models can be trained |
| Signing SDK | Medium | Requires key infrastructure |
| Trust Graph | **Very High** | Data network effect |
| Attestation Network | **Extremely High** | Multi-party trust web |
| Protocol Standard | **Monopoly** | First-mover + adoption lock-in |

---

## 10. What Breaks If KTN Disappears

At Phase 4 adoption:

| Stakeholder | Impact |
|-------------|--------|
| Publishers | Cannot prove content authenticity |
| Readers | Cannot verify what they're reading |
| Advertisers | Cannot assess content quality/safety |
| Regulators | Lose AI transparency enforcement tool |
| Search engines | Lose content trust signal |
| Courts | Lose admissible provenance evidence |
| AI companies | Cannot prove model output provenance |
| Journalists | Cannot differentiate from AI-generated content |

**Answer: Content trust collapses.**

---

## Appendix A: Comparison with Existing Standards

| Feature | C2PA | KTN |
|---------|------|-----|
| Signing | ✅ | ✅ |
| Verification network | ❌ | ✅ |
| Trust graph | ❌ | ✅ |
| Attestation protocol | ❌ | ✅ |
| Origin analysis (detection) | ❌ | ✅ |
| Embeddable badge | ❌ | ✅ |
| Browser extension | ❌ | ✅ |
| Offline verification | ✅ | ✅ |
| Decentralized identity | ❌ | ✅ |
| Network effects | ❌ | ✅ |
| Open protocol | ✅ | ✅ |
