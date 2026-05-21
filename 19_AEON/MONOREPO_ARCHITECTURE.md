# ÆON Monorepo — Production Architecture

Deterministic execution-layer protocol. Event-driven; kernel deterministic; no blockchain logic; services isolated.

---

## Architecture Diagram

```
/*
 * AEON Service Topology (event-driven, no sync RPC into kernel)
 *
 *   External Systems (AI / Spatial / Enterprise)
 *              │
 *              ▼
 *   ┌─────────────────────────────┐
 *   │  signal-ingestion (TS)      │  ← Adapters, normalizers, protocol events only
 *   └──────────────┬──────────────┘
 *                  │ NORMALIZED_SIGNAL
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  verification (TS)           │  ← Identity, oracle, ZK; emits VERIFIED_EVENT
 *   └──────────────┬──────────────┘
 *                  │ VERIFIED_EVENT
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  kernel (Rust)               │  ← Deterministic state machine; eligibility only
 *   │  [Kernel Trust Core]         │     No network, no external logic, no unverified input
 *   └──────────────┬──────────────┘
 *                  │ EXECUTION_ELIGIBLE / STATE_CHANGED
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  policy-engine (TS)          │  ← ALLOW/DENY/DELAY; rate limits, governance
 *   └──────────────┬──────────────┘
 *                  │ EXECUTE_ACTION (if ALLOW)
 *                  ▼
 *   ┌─────────────────────────────┐
 *   │  execution-runtime (TS)      │  ← VM orchestration, adapter dispatch, metering
 *   │  [VM Workers & Adapters]     │     Spawn → execute → destroy
 *   └──────────────┬──────────────┘
 *                  │ EXECUTION_CONFIRMED / EXECUTION_FAILED
 *                  ├──────────────────────────────┐
 *                  ▼                              ▼
 *   ┌─────────────────────────────┐   ┌─────────────────────────────┐
 *   │  ledger (TS)                 │   │  telemetry (TS)              │
 *   │  Append-only DAG; audit.     │   │  Event tap, metrics; read-only.
 *   └─────────────────────────────┘   └─────────────────────────────┘
 *
 *   Shared: libs/common-types, libs/event-schema, libs/security (TypeScript).
 *   Kernel is Rust; all other services TypeScript (Node.js).
 *   Communication: async events only (e.g. NATS/Kafka). No synchronous RPC into kernel.
 */
```

---

## Layer Boundaries

| Layer | Service | Responsibility | Tech |
|-------|---------|----------------|------|
| Edge | signal-ingestion | Normalize external inputs → protocol events | TS |
| Trust | verification | Verify identity, oracle, ZK → VERIFIED_EVENT | TS |
| **Core** | **kernel** | **Deterministic eligibility; state machine only** | **Rust** |
| Ledger | ledger | Append-only DAG; decision graph; query | TS |
| Governance | policy-engine | ALLOW/DENY/DELAY; rate limits; governance | TS |
| Execution | execution-runtime | VM workers, adapters, metering | TS |
| Observability | telemetry | Event tap, metrics, traces | TS |

---

## Constraints

- **Event-driven:** All cross-service communication via events (no sync RPC into kernel).
- **Kernel deterministic:** No network, no external logic, no unverified events; state from event replay.
- **No blockchain:** No consensus, no tokens, no chain logic; causal ledger is append-only DAG.
- **Isolation:** Each service in its own process/container; shared only libs (common-types, event-schema).

---

## Monorepo Layout

```
aeon/
├── libs/
│   ├── common-types/     # Shared types (Decision, Policy, etc.)
│   ├── event-schema/     # Event payloads and interface contracts
│   └── security/         # Trust boundaries, hashing, signing (types only)
├── services/
│   ├── kernel/           # Rust — deterministic kernel core
│   ├── ledger/           # TS — append-only DAG; decision graph
│   ├── execution-runtime/# TS — VM orchestration, adapters
│   ├── signal-ingestion/ # TS — adapters, normalizers
│   ├── verification/     # TS — identity, oracle, ZK gateway
│   ├── policy-engine/    # TS — policy evaluation, rate control
│   └── telemetry/        # TS — event tap, metrics
├── apps/
│   └── dashboard/        # TS — UI (React/Next)
├── infra/
│   └── docker/           # Dockerfiles, compose
├── docs/aeon/
│   └── ARCHITECTURE_FOUNDATION.md  # Philosophy, map, event contracts
└── MONOREPO_ARCHITECTURE.md (this file)
```

## Event-Driven Interface Contracts

All cross-service interaction is structured events. See `libs/event-schema` and `docs/aeon/ARCHITECTURE_FOUNDATION.md`.

| Producer | Event | Consumer(s) |
|----------|-------|-------------|
| signal-ingestion | NORMALIZED_SIGNAL | verification |
| verification | VERIFIED_EVENT | kernel |
| kernel | STATE_CHANGED, EXECUTION_ELIGIBLE | ledger, telemetry, policy-engine |
| policy-engine | EXECUTE_ACTION, POLICY_AUDIT | execution-runtime, ledger, telemetry |
| execution-runtime | EXECUTION_CONFIRMED, EXECUTION_FAILED | ledger, telemetry |

---

## References

- RFC-AEON-0001 (Kernel), 0002 (VM), 0003 (Signal/Verification), 0004 (Ledger), 0005 (Policy), 0006 (Node), 0007 (Telemetry), 0008 (SDK), 0009 (Security), 0010 (Deployment), 0011 (Economics) — see `research/RFC-AEON-*.md`.
