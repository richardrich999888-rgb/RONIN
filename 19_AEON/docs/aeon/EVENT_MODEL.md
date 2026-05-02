# AEON Event Model

**Authority:** Event Architecture Lead + Kernel Interface Designer. Canonical language for all service communication.

## Definition

The AEON Event Model is the **deterministic, versioned protocol event system** that every service must obey. If the event model is wrong, the whole architecture collapses.

## Requirements

- Enforce kernel isolation
- Enable deterministic replay
- Support distributed execution later
- Align with RFC-AEON-0001 through RFC-AEON-0011

No service may communicate outside this model.

## Principles

1. **Events are immutable** — once emitted, an event cannot be modified.
2. **Events define system state** — services react to events instead of calling each other directly.
3. **Deterministic ordering** — every event includes: `decision_id`, `event_id`, `nonce`, `timestamp`, `payload_hash`, `version` (protocol_version).
4. **Versioned protocol** — every event schema includes `protocol_version` to prevent breaking upgrades.

## Canonical event types

| Type | Producer | Consumer(s) |
|------|----------|-------------|
| SIGNAL_RECEIVED | signal-ingestion | verification |
| SIGNAL_VERIFIED | verification | kernel |
| STATE_CHANGED | kernel | ledger, telemetry, policy-engine |
| POLICY_DECISION | policy-engine | ledger, telemetry |
| EXECUTION_ELIGIBLE | kernel | policy-engine |
| EXECUTE_ACTION | policy-engine | execution-runtime |
| EXECUTION_CONFIRMED | execution-runtime | kernel, ledger, telemetry |
| EXECUTION_FAILED | execution-runtime | kernel, ledger, telemetry |
| RESOURCE_ACCOUNTED | execution-runtime | ledger, telemetry |
| LEDGER_APPENDED | ledger | telemetry |
| TELEMETRY_CAPTURED | telemetry | (sink) |
| TIME_TICK | timer | kernel |

## Event contract rules

- **Kernel accepts only:** SIGNAL_VERIFIED, TIME_TICK, EXECUTION_CONFIRMED, EXECUTION_FAILED
- **Execution Runtime accepts only:** EXECUTE_ACTION
- **Verification layer emits only:** SIGNAL_VERIFIED

Reject illegal events at the boundary (compile-time where possible; runtime validation otherwise).

## Replay compatibility

Design invariant: **replaying the full event stream rebuilds identical kernel state.**

Implications:

- No dynamic timestamps in state logic — use `event.metadata.timestamp`.
- No floating state outside events — all state derived from the event stream.

## Implementation

- **TypeScript:** `libs/event-schema` — `AEONEvent` base, typed union, `validateEventStructure()`, `validateNonceSequence()`, `validatePayloadHash()`, example payloads.
- **Rust:** `libs/aeon-events` — `AeonEvent`, `AeonEventPayload`, `kernel_accepted()`, `runtime_accepted()`, JSON roundtrip.
- **JSON Schema:** `libs/event-schema/schemas/aeon-event.json` — base structure.

## References

- RFC-AEON-0001 (Kernel), 0003 (Signal/Verification), 0004 (Ledger), 0007 (Telemetry)
- `libs/event-schema/README.md`, `libs/aeon-events/README.md`
- `docs/aeon/ARCHITECTURE_FOUNDATION.md`
