# KAIRON THREAT MODEL & RISK ASSESSMENT (STQC-002)

**Classification:** CONFIDENTIAL  
**Version:** 1.0.0  
**Effective Date:** 2025-12-25  
**Methodology:** STRIDE (Spoofing, Tampering, Repudiation, Information Disclosure, Denial of Service, Elevation of Privilege)

---

## 1. ASSET IDENTIFICATION

The following assets are critical to KAIRON's operation and must be protected:

| Asset ID | Name | Description | Integrity Requirement | Availability Requirement |
|----------|------|-------------|-----------------------|--------------------------|
| AST-01 | **Causal Log** | The append-only sequence of ops | Critical | High |
| AST-02 | **Private Keys** | Ed25519 identity keys | Critical | High |
| AST-03 | **Capability Tokens** | Authorization grants | High | High |
| AST-04 | **Snapshot Data** | Periodic state checkpoints | High | Medium |
| AST-05 | **Peer Table** | List of known good peers | Medium | High |

---

## 2. THREAT ENUMERATION (STRIDE ANALYSIS)

### 2.1 Spoofing Identity
*   **Threat T-01:** A malicious node attempts to impersonate a trusted peer to inject false operations.
*   **Likelihood:** Medium.
*   **Mitigation:** `IdentityGuard` verifies cryptographic signatures on every operation. Keys are never transmitted over the wire.
*   **Residual Risk:** Low.

### 2.2 Tampering with Data
*   **Threat T-02:** An attacker modifies an existing log entry on disk or during transit to corrupt system state.
*   **Likelihood:** Low (requires OS access).
*   **Mitigation:**
    *   **In-Transit:** TLS 1.3 for all peer communication.
    *   **At-Rest:** Log entries form a hash chain (Merkle-DAG back-linking). Any modification breaks the chain hash validation.
*   **Residual Risk:** Very Low.

### 2.3 Repudiation
*   **Threat T-03:** A user performs a malicious action and later claims they did not do it.
*   **Likelihood:** Medium.
*   **Mitigation:** All operations are strictly signed by the user's private key. The signature is stored permanently in the `LogStore`.
*   **Residual Risk:** Low.

### 2.4 Information Disclosure
*   **Threat T-04:** An unauthorized user reads sensitive data from the log.
*   **Likelihood:** High.
*   **Mitigation:**
    *   KAIRON itself does not enforce read-confidentiality (encryption is an application-layer concern).
    *   **Control:** `CapabilityGuard` limits which keys a user can query/subscribe to.
*   **Residual Risk:** Medium (Application Developer Responsibility).

### 2.5 Denial of Service (DoS)
*   **Threat T-05:** An attacker floods the system with valid but massive operations to exhaust RAM/CPU.
*   **Likelihood:** High.
*   **Mitigation:**
    *   `RateLimitGuard`: Token bucket algorithm limits ops/sec per identity.
    *   `ResourceGuard`: Enforces max payload size (10MB default) and max operational depth.
*   **Residual Risk:** Low.

### 2.6 Elevation of Privilege
*   **Threat T-06:** A standard user attempts to perform administrative actions (e.g., changing schema).
*   **Likelihood:** Low.
*   **Mitigation:** Role-Based Access Control (RBAC) enforced by `CapabilityGuard`. Admin capabilities require a separate root-signed token.
*   **Residual Risk:** Low.

---

## 3. ATTACK SURFACE REDUCTION

KAIRON minimizes its attack surface through the following architectural decisions:
1.  **No Dynamic Queries:** KAIRON does not support arbitrary SQL or script injection. Only pre-defined CRDT operations are allowed.
2.  **No External Dependencies:** The core has zero runtime dependencies, eliminating supply chain attack vectors in the critical path.
3.  **Fail-Safe Defaults:** The `ExecutionGate` defaults to "Deny All" unless a guard explicitly permits an operation.

---

## 4. RISK ACCEPTANCE REGISTRY

The following risks are acknowledged and accepted:
1.  **Risk R-01 (Confidentiality):** Data is stored in plaintext on disk to allow for compression and indexing. (Mitigation: OS-level disk encryption).
2.  **Risk R-02 (Sybil Attack):** A dedicated attacker creates 1000s of identities. (Mitigation: Out-of-band identity provisioning required for write access).

---
