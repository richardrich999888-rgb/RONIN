# KAIRON MASTER SECURITY POLICY (STQC-001)

**Classification:** CONFIDENTIAL  
**Version:** 1.0.0  
**Effective Date:** 2025-12-25  
**Owner:** KAIRON Security Authority  

---

## 1. PURPOSE AND SCOPE

This document establishes the strategic information security requirements for the KAIRON Distributed State Infrastructure. It is designed to meet the compliance mandates of the Standardisation Testing and Quality Certification (STQC) Directorate, Government of India.

**Scope:** This policy applies to all KAIRON Nodes, Relay Services, and associated operational personnel.

---

## 2. CORE SECURITY PRINCIPLES

### 2.1 The Principle of "Zero-Trust Mutation"
KAIRON assumes that no participant—client, peer, or administrator—is inherently trusted. All state transitions (mutations) must be cryptographically authorized and algorithmically validated before acceptance.

### 2.2 The Principle of "Causal Integrity"
The causal history of data is immutable. No operation can be logically inserted into the past without invalidating the cryptographic hash chain of the specific timeline.

---

## 3. ACCESS CONTROL POLICY (ACP)

### 3.1 Identity Management
-   **Requirement:** All entities (users and nodes) must possess a globally unique identifier (DID or UUID).
-   **Authentication:** Authentication shall be performed via Ed25519 asymmetric key pairs. Password-based authentication is explicitly prohibited for node-to-node communication.
-   **Implementation:** `IdentityGuard` module.

### 3.2 Capability-Based Authorization
-   **Requirement:** Access to resources is granted via unforgeable "Capabilities" (tokens) rather than Access Control Lists (ACLs).
-   **Scope Restriction:** Capabilities must be scoped to specific resource paths (e.g., `read:/db/users/wildcard`) and time windows.
-   **Implementation:** `CapabilityGuard` module.

---

## 4. CRYPTOGRAPHIC POLICY

### 4.1 Algorithms
KAIRON strictly mandates the use of FIPS 140-2 or NIST-approved cryptographic primitives:
| Function | Algorithm | Strength |
|----------|-----------|----------|
| Hashing | SHA-256 | 256-bit |
| Signatures | Ed25519 / Schnorr | 128-bit security |
| Key Exchange | X25519 | 128-bit security |
| HMAC | HMAC-SHA256 | 256-bit |

### 4.2 Key Life-Cycle Management
-   **Generation:** Keys must be generated using a cryptographically secure pseudo-random number generator (CSPRNG).
-   **Storage:** Private keys must never be stored in plaintext. They should be encrypted at rest using AES-256-GCM or stored in a Hardware Security Module (HSM).

---

## 5. AUDIT AND ACCOUNTABILITY POLICY

### 5.1 Event Logging
-   **Requirement:** The system must generate an immutable audit trail for the following events:
    1.  Node startup and shutdown.
    2.  Successful and failed authentication attempts.
    3.  Schema or policy changes.
    4.  Detected conflicts or integrity violations.
-   **Data Retention:** Audit logs must be retained for a minimum of 365 days.

### 5.2 Time Synchronization
-   **Requirement:** While KAIRON uses Hybrid Logical Clocks (HLC) for ordering, system wall clocks must be synchronized via NTP to UTC +00:00 to ensure audit log correlation.

---

## 6. SYSTEM INTEGRITY AND RESILIENCE

### 6.1 State Verification
-   **Requirement:** The system must periodically perform a "Determinism Check" by replaying the operation log from a known snapshot and verifying the resulting state hash matches the advertised state.

### 6.2 Malicious Input Protection
-   **Requirement:** All incoming data payloads must be sanitized and validated against a strict schema before processing.
-   **Rate Limiting:** To prevent Denial of Service (DoS), all interfaces must enforce Token Bucket rate limiting.

---

## 7. POLICY ENFORCEMENT

Violations of this policy will be detected by the `ExecutionGate` runtime component. The `ExecutionGate` is configured to **Fail Closed**—if a policy check cannot be completed (e.g., due to downstream service failure), the operation must be rejected.

---
**Approved By:**
[Signature]
Chief Information Security Officer
VANIAN TECHNOLOGIES PRIVATE LIMITED
