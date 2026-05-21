# KAIRON Compliance Report Template

**Standard:** KAIRON Trust Standard v1 (KTS/v1)  
**Governance:** Agent Governance Extension v1.0 (AGE-1.0)  
**Classification:** INTERNAL — CONFIDENTIAL

---

## Report Metadata

| Field | Value |
|-------|-------|
| **Report ID** | `RPT-{YYYY-MM-DD}-{sequential}` |
| **Generated** | {ISO 8601 timestamp} |
| **Reporting Period** | {start_date} — {end_date} |
| **System Version** | KTS/v1 · Pipeline v{version} |
| **Prepared By** | KAIRON Automated Compliance Engine |
| **Classification** | {INTERNAL / CONFIDENTIAL / RESTRICTED} |

---

## 1. Executive Summary

During the reporting period **{start_date}** to **{end_date}**, the KAIRON Trust Pipeline processed **{total_requests}** content evaluation requests.

| Metric | Value |
|--------|-------|
| Total evaluations | {total_requests} |
| AI-detected content | {ai_count} ({ai_pct}%) |
| Human-verified content | {human_count} ({human_pct}%) |
| Uncertain / escalated | {uncertain_count} ({uncertain_pct}%) |
| Average latency | {avg_latency_ms}ms |
| P99 latency | {p99_latency_ms}ms |
| Uptime | {uptime_pct}% |
| Zero-downtime deployments | {deployment_count} |

---

## 2. Evaluation Distribution

### 2.1 Verdict Breakdown

| Verdict | Count | Percentage | Trend |
|---------|-------|------------|-------|
| AI_GENERATED | {count} | {pct}% | {↑↓→} |
| HUMAN | {count} | {pct}% | {↑↓→} |
| UNCERTAIN | {count} | {pct}% | {↑↓→} |

### 2.2 Content Type Breakdown

| Content Type | Count | AI Rate | Avg Latency |
|-------------|-------|---------|-------------|
| Text | {count} | {pct}% | {ms}ms |
| Image | {count} | {pct}% | {ms}ms |
| Video | {count} | {pct}% | {ms}ms |
| Audio | {count} | {pct}% | {ms}ms |

### 2.3 Risk Distribution

| Risk Level | Count | Percentage |
|------------|-------|------------|
| LOW | {count} | {pct}% |
| MEDIUM | {count} | {pct}% |
| HIGH | {count} | {pct}% |
| LOW_CONFIDENCE | {count} | {pct}% |

---

## 3. Cryptographic Integrity

### 3.1 Audit Chain Verification

| Metric | Value |
|--------|-------|
| Total audit entries | {total_entries} |
| Hash chain verifications performed | {verification_count} |
| Chain integrity failures | **{failure_count}** |
| Signature verifications (KTS v1) | {sig_count} |
| Signature failures | **{sig_failure_count}** |

### 3.2 Proof Reproducibility

All evaluations produce deterministic content classification hashes. Given identical inputs and model version:

| Property | Status |
|----------|--------|
| Content classification hash determinism | ✅ Verified |
| Transaction proof hash uniqueness | ✅ Verified |
| Canonical payload byte-identity (Gateway ↔ KVS) | ✅ Verified |

---

## 4. Pipeline Performance

### 4.1 Service Latency (P50 / P95 / P99)

| Service | P50 | P95 | P99 |
|---------|-----|-----|-----|
| AIP (identity) | {ms}ms | {ms}ms | {ms}ms |
| PRISM (detection) | {ms}ms | {ms}ms | {ms}ms |
| PCE (provenance) | {ms}ms | {ms}ms | {ms}ms |
| NECA (entropy) | {ms}ms | {ms}ms | {ms}ms |
| CCVL (scoring) | {ms}ms | {ms}ms | {ms}ms |
| VCP (proof) | {ms}ms | {ms}ms | {ms}ms |
| Chrono (audit) | {ms}ms | {ms}ms | {ms}ms |
| **End-to-end** | **{ms}ms** | **{ms}ms** | **{ms}ms** |

### 4.2 Availability

| Service | Uptime | Incidents |
|---------|--------|-----------|
| Gateway | {pct}% | {count} |
| PRISM | {pct}% | {count} |
| PCE | {pct}% | {count} |
| NECA | {pct}% | {count} |
| CCVL | {pct}% | {count} |
| VCP | {pct}% | {count} |
| Chrono | {pct}% | {count} |

---

## 5. Governance Activity (AGE)

### 5.1 Sentinel Policy Enforcement

| Metric | Value |
|--------|-------|
| Actions evaluated | {count} |
| Allowed | {count} |
| Warned | {count} |
| Denied | {count} |
| Kill switch activations | {count} |
| Policy compilations | {count} |
| Average policy hash changes | {count} per period |

### 5.2 Drift Detection (Compass)

| Metric | Value |
|--------|-------|
| Total state updates | {count} |
| Drift alerts raised | {count} |
| HIGH severity alerts | {count} |
| MEDIUM severity alerts | {count} |
| Baseline recalibrations | {count} |

### 5.3 Human Escalation (Beacon)

| Class | Created | Responded | Timed Out | Avg Response Time |
|-------|---------|-----------|-----------|-------------------|
| Critical | {count} | {count} | {count} | {time} |
| Urgent | {count} | {count} | {count} | {time} |
| Approval | {count} | {count} | {count} | {time} |
| Advisory | {count} | {count} | {count} | {time} |

### 5.4 Agent Lifecycle (Cradle)

| Transition | Count |
|------------|-------|
| Registered → Active | {count} |
| Active → Updating | {count} |
| Updating → Active | {count} |
| Active → Deprecated | {count} |
| Deprecated → Terminated | {count} |
| Invalid transitions (rejected) | {count} |

---

## 6. Regulatory Alignment

### 6.1 EU AI Act Compliance

| Requirement | KAIRON Coverage | Status |
|-------------|-----------------|--------|
| AI content identification | PRISM + CCVL tri-state verdict | ✅ |
| Audit trail for AI decisions | Chrono hash-chain (immutable) | ✅ |
| Explainability of decisions | EEE decision basis + evidence block | ✅ |
| Human oversight mechanism | Beacon escalation protocol | ✅ |
| Risk classification | 4-tier risk levels (LOW → HIGH) | ✅ |
| Technical documentation | KTS v1 standardized output | ✅ |

### 6.2 US Executive Order on AI (14110)

| Requirement | KAIRON Coverage | Status |
|-------------|-----------------|--------|
| AI content watermark detection | PCE watermark + C2PA detection | ✅ |
| Provenance verification | PCE multi-signal provenance | ✅ |
| Secure AI development | Ed25519 signed, hash-chained proofs | ✅ |
| Red-teaming support | Deterministic reproduction via VCP | ✅ |

### 6.3 NIST AI RMF

| Function | KAIRON Mapping |
|----------|----------------|
| Govern | AGE Sentinel + Arbiter + Beacon |
| Map | KTS v1 standardized taxonomy |
| Measure | PRISM + NECA + CCVL scoring |
| Manage | Compass drift detection + Rewind rollback |

---

## 7. Incident Log

| Date | Severity | Description | Resolution | Duration |
|------|----------|-------------|------------|----------|
| {date} | {severity} | {description} | {resolution} | {duration} |

---

## 8. Recommendations

1. {recommendation_1}
2. {recommendation_2}
3. {recommendation_3}

---

## 9. Attestation

This report was generated automatically by the KAIRON Compliance Engine. All metrics are derived from Chrono audit entries with verified hash chain integrity.

| Property | Value |
|----------|-------|
| Report hash | SHA-256({report_content}) |
| Signed by | KAIRON Compliance Engine |
| Signature | Ed25519({report_hash}) |
| Verification | `POST /v1/verify` with report artifact |

---

**End of Report**
