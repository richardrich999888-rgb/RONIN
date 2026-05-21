# KAIRON Pilot Use Cases

---

## Scenario A: Government — AI Content Verification for Public Communications

### Problem

Government agencies publish thousands of documents, press releases, and public communications daily. With the rise of AI-generated content, agencies face a critical challenge:

**How do you verify that content distributed through official channels is authentic and has not been AI-generated or tampered with?**

Risks include:
- AI-generated disinformation distributed through compromised channels
- Deepfake images/videos attached to official communications
- Synthetic text inserted into policy documents or legal filings
- No audit trail for content verification decisions
- Inability to comply with AI transparency mandates (EU AI Act, US EO 14110)

### Integration Flow

```
┌─────────────────────────────────────────────────────────────┐
│                  Government CMS / Portal                     │
│                                                              │
│   Content uploaded by staff                                  │
│           │                                                  │
│           ▼                                                  │
│   ┌───────────────┐     ┌─────────────────────────────┐     │
│   │  KAIRON SDK   │────▶│  KAIRON Gateway              │     │
│   │  (Python)     │     │  POST /v1/trust/evaluate      │     │
│   └───────────────┘     │                               │     │
│           │              │  AIP → PRISM → NECA → CCVL   │     │
│           │              │  → VCP → Chrono               │     │
│           │              └──────────────┬────────────────┘     │
│           ▼                             │                      │
│   ┌───────────────┐                     ▼                      │
│   │  Decision     │     ┌─────────────────────────────┐       │
│   │  Engine       │     │   Response                   │       │
│   │               │     │   verdict: "AI" / "HUMAN"    │       │
│   │  if AI:       │◀────│   confidence: 0.92           │       │
│   │    quarantine  │     │   trace_id: uuid             │       │
│   │  if HUMAN:    │     │   kts: { signed proof }      │       │
│   │    publish     │     └─────────────────────────────┘       │
│   │  if UNCERTAIN:│                                           │
│   │    escalate    │     ┌─────────────────────────────┐       │
│   │    to officer  │     │  KVS (Independent Verify)   │       │
│   └───────────────┘     │  POST /v1/verify             │       │
│                          │  → 5-check verification      │       │
│   ┌───────────────┐     └─────────────────────────────┘       │
│   │  Audit        │                                           │
│   │  Dashboard    │     ┌─────────────────────────────┐       │
│   │               │────▶│  Compliance Report           │       │
│   │  Real-time    │     │  GET /v1/audit/{trace_id}    │       │
│   │  monitoring   │     │  Immutable hash chain        │       │
│   └───────────────┘     └─────────────────────────────┘       │
└─────────────────────────────────────────────────────────────┘
```

### Integration Steps

1. **Install KAIRON SDK** in existing CMS or content management system
2. **Hook into content upload pipeline** — every new document/image/video is sent to KAIRON before publishing
3. **Configure decision rules:**
   - `verdict = "HUMAN"` → auto-publish
   - `verdict = "AI"` → quarantine + alert content officer
   - `verdict = "UNCERTAIN"` → queue for manual review
4. **Store KTS v1 proof** alongside published content as a verifiable trust certificate
5. **Generate weekly compliance reports** from Chrono audit trail

### Expected Outcomes

| Metric | Before KAIRON | After KAIRON |
|--------|---------------|--------------|
| AI content detection rate | Manual review only | 95%+ automated |
| Time to detect synthetic content | Days / Never | < 1 second |
| Audit trail completeness | Partial logs | 100% hash-chained |
| Regulatory compliance evidence | None | Automated KTS v1 certificates |
| Staff hours for content verification | 40+ hrs/week | < 5 hrs/week (review only) |

### Implementation Code

```python
import requests

KAIRON_URL = "https://kairon.agency.gov"
API_KEY = "govt-pilot-key-001"

def verify_before_publish(document_path, content_type="text"):
    with open(document_path, "rb") as f:
        response = requests.post(
            f"{KAIRON_URL}/v1/trust/evaluate",
            headers={"X-API-Key": API_KEY},
            files={"content": f},
            data={
                "content_type": content_type,
                "agent_token": get_staff_token(),
            },
        )

    result = response.json()

    if result["risk_verdict"] == "HUMAN" and result["confidence"] > 0.7:
        publish(document_path, kts_proof=result.get("kts"))
        log_audit(result["trace_id"], "PUBLISHED")
    elif result["risk_verdict"] == "AI":
        quarantine(document_path)
        alert_officer(result["trace_id"], result["decision_basis"])
    else:
        queue_manual_review(document_path, result["trace_id"])

    return result
```

---

## Scenario B: Enterprise — AI Content Moderation & Compliance Platform

### Problem

Enterprise platforms (SaaS, marketplaces, media companies, financial institutions) face increasing regulatory pressure to:

- Detect and label AI-generated content on their platforms
- Prevent AI-generated financial reports or legal documents from being passed off as human-authored
- Maintain auditable records of all AI content decisions
- Provide explainable, reproducible AI moderation decisions
- Comply with content authenticity requirements across jurisdictions

The challenge is doing this **at scale** (millions of pieces of content per day) with **zero false positive tolerance** for high-value content and **sub-second latency** for user-facing flows.

### Integration Flow

```
┌─────────────────────────────────────────────────────────────┐
│                  Enterprise Platform                         │
│                                                              │
│   User uploads content                                       │
│           │                                                  │
│           ▼                                                  │
│   ┌───────────────────────────────────────────────┐         │
│   │  Content Ingestion Service                     │         │
│   │  (existing microservice)                       │         │
│   │                                                │         │
│   │  1. Store content in object store              │         │
│   │  2. Call KAIRON evaluation                     │         │
│   │  3. Route based on verdict                     │         │
│   └──────────────────┬────────────────────────────┘         │
│                       │                                      │
│           ┌───────────┼───────────┐                         │
│           ▼           ▼           ▼                          │
│   ┌──────────┐ ┌──────────┐ ┌──────────┐                   │
│   │ TRUSTED  │ │ SUSPECT  │ │ REJECTED │                    │
│   │          │ │          │ │          │                     │
│   │ Publish  │ │ Queue    │ │ Block    │                    │
│   │ + label  │ │ manual   │ │ + notify │                    │
│   │ "✓ Veri- │ │ review   │ │ user     │                    │
│   │  fied"   │ │          │ │          │                     │
│   └──────────┘ └──────────┘ └──────────┘                   │
│                                                              │
│   ┌─────────────────────────────────────────────────┐       │
│   │  Webhook Receiver                                │       │
│   │  (KAIRON sends results async for batch)          │       │
│   │                                                  │       │
│   │  Verifies: X-Kairon-Webhook-Signature            │       │
│   │  Routes:   verdict → downstream action           │       │
│   └─────────────────────────────────────────────────┘       │
│                                                              │
│   ┌─────────────────────────────────────────────────┐       │
│   │  Compliance Dashboard                            │       │
│   │                                                  │       │
│   │  • Real-time AI detection rate                   │       │
│   │  • Content type breakdown                        │       │
│   │  • Escalation queue                              │       │
│   │  • Regulatory reports (monthly)                  │       │
│   └─────────────────────────────────────────────────┘       │
└─────────────────────────────────────────────────────────────┘
```

### Integration Steps

1. **Add KAIRON SDK to content ingestion pipeline** — intercept content at upload time
2. **Configure per-client policies** via `X-Kairon-Client-Id` header and policy overrides
3. **Set up webhook receiver** for async batch processing of large media files
4. **Implement decision routing:**

```javascript
// Node.js webhook handler
app.post('/kairon/webhook', (req, res) => {
    // Verify webhook signature
    const timestamp = req.headers['x-kairon-webhook-timestamp'];
    const signature = req.headers['x-kairon-webhook-signature'];
    const payload = `${timestamp}.${JSON.stringify(req.body)}`;

    if (!verifyHmacSha256(payload, WEBHOOK_SECRET, signature)) {
        return res.status(401).send('invalid signature');
    }

    const result = req.body;

    switch (result.risk_verdict) {
        case 'HUMAN':
            publishContent(result.request_id, {
                verified: true,
                kts_proof: result.kts,
                confidence: result.confidence
            });
            break;
        case 'AI':
            if (result.confidence > 0.9) {
                blockContent(result.request_id, result.decision_basis);
            } else {
                flagForReview(result.request_id, result.trace_id);
            }
            break;
        case 'UNCERTAIN':
            queueManualReview(result.request_id, result.trace_id);
            break;
    }

    res.status(200).send('ok');
});
```

5. **Generate compliance reports** weekly using Chrono audit export
6. **Independent verification** — compliance team uses KVS to spot-check any decision

### Expected Outcomes

| Metric | Before KAIRON | After KAIRON |
|--------|---------------|--------------|
| AI content detection | 0% automated | 95%+ at scale |
| Moderation latency | 24-48 hrs (manual) | < 500ms (automated) |
| False positive rate | N/A | < 2% |
| Audit trail for regulators | Spreadsheets | Immutable hash chain |
| Monthly compliance report generation | 3-5 days manual | 1 click, automated |
| Content throughput | Bottlenecked by humans | 1000+ evaluations/sec |

### Compliance Value

| Regulation | KAIRON Feature | Evidence |
|------------|---------------|----------|
| EU AI Act Art. 50 | AI content labeling | KTS v1 verdict + explainability |
| EU AI Act Art. 13 | Transparency | Decision basis + evidence block |
| GDPR Art. 22 | Automated decision explainability | EEE trace + audit log |
| SOC 2 Type II | Audit trail integrity | Chrono hash chain + export |
| US EO 14110 | AI content authentication | PCE provenance + C2PA detection |

---

## Pilot Comparison

| Dimension | Scenario A (Govt) | Scenario B (Enterprise) |
|-----------|-------------------|-------------------------|
| Volume | 100s-1000s/day | 100K-1M+/day |
| Latency tolerance | 1-5 seconds | < 500ms |
| Primary concern | National security | Regulatory compliance |
| Decision flow | Sync (block before publish) | Async (webhook) |
| Audit requirement | Mandatory, immutable | SOC 2 / regulatory |
| Integration point | CMS upload hook | Content ingestion service |
| KVS usage | Compliance spot-checks | Automated verification |
| AGE usage | Beacon escalation to officers | Sentinel policy + drift |
