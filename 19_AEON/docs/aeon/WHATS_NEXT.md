# AEON — What’s Next

**Done so far (Prompts 01–05 + bus wiring):**

- **01** — Architecture foundation, monorepo layout, layer boundaries, event contracts, README philosophy.
- **02** — Event model: canonical AEONEvent (TS + Rust), validation, JSON schema, replay-safe comments.
- **03** — Kernel: state machine, decision model, guards, `apply_event`, `replay`, kernel_store, unit tests.
- **04** — Event bus: transport abstraction, InMemoryTransport, router, publisher/subscriber, replay engine, example.
- **05** — Execution VM: instruction engine, resource meter, sandbox executor, adapter interface + mock, `processExecuteAction`.
- **Kernel adapter** — Subscribes to `SIGNAL_VERIFIED`; feeds kernel stdin; publishes `STATE_CHANGED` / `EXECUTION_ELIGIBLE` to bus.
- **Verification** — `createVerification({ transport })`: subscribe `SIGNAL_RECEIVED`, validate, publish `SIGNAL_VERIFIED`.
- **Policy-engine** — `createPolicyEngine({ transport })`: subscribe `EXECUTION_ELIGIBLE`, evaluate ALLOW, publish `EXECUTE_ACTION`.
- **Execution-runtime bus** — `createBusRunner({ transport, contractRegistry, adapterRegistry, getAllowedAdapters })`: subscribe `EXECUTE_ACTION`, run VM, publish `EXECUTION_CONFIRMED` / `EXECUTION_FAILED`.
- **Signal-ingestion** — `createSignalIngestion({ transport })`: `ingest(signal)` builds and publishes `SIGNAL_RECEIVED`.

---

## Next (in pipeline order)

### 1. ~~Wire services to the event bus~~ ✓

- Kernel adapter, verification, policy-engine, execution-runtime bus runner, signal-ingestion are wired. All use shared transport; no direct service-to-service calls.

### 2–5. ~~Signal-ingestion, verification, policy-engine, execution-runtime~~ ✓

- See “Done so far” above.

### 6. Implement ledger (TS) — next

- **RFC-AEON-0004.** Append-only causal DAG. Consume `STATE_CHANGED`, `EXECUTION_CONFIRMED`/`FAILED`, `POLICY_AUDIT`; append nodes/edges; expose query API.
- No execution trigger; audit and replay only.

### 7. Implement telemetry (TS)

- **RFC-AEON-0007.** Event tap: subscribe to protocol events; metrics and traces; read-only, non-intrusive.
- No mutation of state or execution path.

### 8. End-to-end integration

- Single-node run: start bus (InMemoryTransport), then signal-ingestion, verification, kernel adapter, policy-engine, execution-runtime, ledger, telemetry.
- One happy path: external signal → SIGNAL_RECEIVED → SIGNAL_VERIFIED → kernel → STATE_CHANGED + EXECUTION_ELIGIBLE → policy EXECUTE_ACTION → runtime → EXECUTION_CONFIRMED → ledger + telemetry.
- Integration tests using event bus + replay where appropriate.

### 9. SDK (RFC-AEON-0008)

- Developer API: `submitSignal`, `getDecisionState`, event streams (e.g. `onExecutionEligible`, `onExecutionConfirmed`).
- No direct kernel/ledger writes; all via verified APIs and bus.

### 10. Deployment and ops

- **RFC-AEON-0010.** Docker/compose already present; add single-node runbook, env config, optional NATS when moving to multi-node.
- Fix monorepo install: ensure `npm install` (or pnpm) at repo root correctly links workspaces so `@aeon/event-schema`, `@aeon/event-bus`, etc. resolve (e.g. avoid `workspace:*` if using npm without support).

---

## Suggested order

1. ~~**Kernel adapter**~~ ✓
2. ~~**Verification**~~ ✓
3. ~~**Policy-engine**~~ ✓
4. ~~**Execution-runtime** (bus runner)~~ ✓
5. ~~**Signal-ingestion**~~ ✓
6. **Ledger** — append and query so state is durable and auditable.
7. **Telemetry** — metrics/traces without changing behavior.
8. **E2E + SDK + deployment** — integration, developer API, and runbook.

---

## Reference

- Architecture: `docs/aeon/ARCHITECTURE_FOUNDATION.md`, `MONOREPO_ARCHITECTURE.md`
- RFCs: `research/RFC-AEON-0001.md` … `RFC-AEON-0011.md`
- Event model: `libs/event-schema`, `libs/aeon-events` (Rust)
- Event bus: `libs/event-bus`
