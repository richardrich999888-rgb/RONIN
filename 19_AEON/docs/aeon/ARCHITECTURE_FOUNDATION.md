# AEON Architecture Foundation

**Authority:** Chief Architect + Systems Council. Non-negotiable before feature implementation.

---

## AEON Execution Kernel Philosophy

AEON is defined as:

> **A deterministic execution substrate that converts verified probabilistic signals into safe automated actions.**

It is **NOT**:
- a blockchain clone
- a token platform
- a metaverse framework
- an AI model runtime

Every architectural decision must reinforce this **execution-kernel identity**. The kernel is the single trust core: side-effect free, deterministic, event-driven, and unaware of external APIs. Probabilistic or heuristic behavior is permitted only **outside** the trust boundary (signal ingestion, external adapters). Inside kernel, policy engine, and VM scheduler: **deterministic only**.

---

## High-Level Architecture Map (Comments)

```
/*
 * AEON SERVICE TOPOLOGY — Event-driven; no sync RPC into kernel.
 *
 *   External Systems (AI / Spatial / Enterprise)
 *              │
 *              ▼
 *   ┌─────────────────────────────┐
 *   │  signal-ingestion (TS)      │  Edge. Normalize → protocol events only.
 *   └──────────────┬──────────────┘
 *                  │ NORMALIZED_SIGNAL
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  verification (TS)          │  Trust. Identity, oracle, ZK → VERIFIED_EVENT.
 *   └──────────────┬──────────────┘
 *                  │ VERIFIED_EVENT
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  kernel (Rust)               │  CORE. Deterministic state machine; eligibility only.
 *   │  [Kernel Trust Core]         │  No network, no external logic, no unverified input.
 *   └──────────────┬──────────────┘
 *                  │ STATE_CHANGED | EXECUTION_ELIGIBLE
 *                  ├──────────────────────────────┐
 *                  ▼                              ▼
 *   ┌─────────────────────────────┐   ┌─────────────────────────────┐
 *   │  ledger (TS)                 │   │  policy-engine (TS)         │
 *   │  Append-only DAG; audit.     │   │  ALLOW/DENY/DELAY; governance.
 *   └─────────────────────────────┘   └──────────────┬──────────────┘
 *                  ▲                                   │ EXECUTE_ACTION (if ALLOW)
 *                  │                                   ▼
 *   ┌──────────────┴─────────────────────────────────────────────────┐
 *   │  execution-runtime (TS)        │  VM orchestration, adapters, metering.
 *   └──────────────┬─────────────────┘
 *                  │ EXECUTION_CONFIRMED | EXECUTION_FAILED
 *                  ├──────────────────────────────┐
 *                  ▼                              ▼
 *   ┌─────────────────────────────┐   ┌─────────────────────────────┐
 *   │  ledger (TS)                 │   │  telemetry (TS)            │
 *   │  Append execution/audit.     │   │  Event tap, metrics; read-only.
 *   └─────────────────────────────┘   └─────────────────────────────┘
 *
 *   Shared libs: common-types, event-schema, security.
 *   Kernel: Rust. All other services: TypeScript (Node.js).
 *   Communication: async events only. Message bus abstraction (no vendor lock).
 */
```

---

## Layer Separation (Domains)

| Domain             | Service           | Responsibility                          | Tech  |
|--------------------|-------------------|----------------------------------------|-------|
| Signal Ingestion   | signal-ingestion  | Normalize external inputs → protocol events | TS    |
| Verification       | verification      | Identity, oracle, ZK → VERIFIED_EVENT   | TS    |
| **Kernel**         | **kernel**        | Deterministic eligibility; state machine only | **Rust** |
| Ledger             | ledger            | Append-only DAG; decision graph; query  | TS    |
| Policy Engine      | policy-engine     | ALLOW/DENY/DELAY; rate limits; governance | TS    |
| Execution Runtime  | execution-runtime | VM workers, adapters, metering         | TS    |
| Telemetry          | telemetry         | Event tap, metrics, traces; read-only   | TS    |

**Rule:** Never mix responsibilities between layers. No synchronous service dependency into kernel.

---

## Event-Driven Interface Contracts

All cross-service interaction is expressed as **structured events**. Contracts are defined in `libs/event-schema`. Direction: producer → event type → consumer(s).

| Producer           | Event Type           | Payload / Contract                    | Consumer(s)        |
|-------------------|----------------------|----------------------------------------|-------------------|
| signal-ingestion  | NORMALIZED_SIGNAL    | origin_did, payload_hash, source, raw_ref | verification      |
| verification      | VERIFIED_EVENT       | decision_id, payload_hash, confidence_score, verification_flag | kernel             |
| kernel            | STATE_CHANGED        | decision_id, previous_state, new_state | ledger, telemetry, policy-engine |
| kernel            | EXECUTION_ELIGIBLE   | decision_id, contract_id, payload_hash | policy-engine     |
| policy-engine     | EXECUTE_ACTION       | decision_id, contract_id, policy_token | execution-runtime |
| policy-engine     | POLICY_AUDIT         | decision_id, policy_id, outcome       | ledger, telemetry  |
| execution-runtime | EXECUTION_CONFIRMED  | decision_id, contract_id, result_ref  | ledger, telemetry |
| execution-runtime | EXECUTION_FAILED     | decision_id, contract_id, error_code  | ledger, telemetry |

**Invariants:**
- Kernel never subscribes to external APIs. Kernel consumes only VERIFIED_EVENT.
- Ledger never triggers execution. Ledger consumes STATE_CHANGED, EXECUTION_*, POLICY_AUDIT.
- Telemetry is read-only; never mutates state or influences execution path.

---

## Engineering Constraints

- **Rust** for deterministic kernel logic (state machine, transitions).
- **TypeScript (Node.js)** for orchestration services (signal-ingestion, verification, policy-engine, execution-runtime, telemetry, ledger).
- **Containerized** microservices; one process per service.
- **Message bus abstraction:** events over a transport (NATS/Kafka/etc.); no hard vendor lock in shared libs.

---

## Architectural Guardrails

Before any code or plan:

1. Does this introduce **nondeterminism** into kernel? → If yes, redesign.
2. Does this **blur the trust boundary**? → If yes, redesign.
3. Does this violate **RFC-AEON-0001 through RFC-AEON-0011**? → If yes, align or redesign.
4. Does this **couple execution logic to external systems**? → If yes, redesign.

---

## References

- RFC-AEON-0001 (Kernel), 0002 (VM), 0003 (Signal/Verification), 0004 (Ledger), 0005 (Policy), 0006 (Node), 0007 (Telemetry), 0008 (SDK), 0009 (Security), 0010 (Deployment), 0011 (Economics) — `research/RFC-AEON-*.md`.
- Event schema and types: `libs/event-schema`, `libs/common-types`, `libs/security`.
- Monorepo layout: `MONOREPO_ARCHITECTURE.md`.
