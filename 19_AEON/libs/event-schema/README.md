# AEON Event Schema

Canonical event model for the AEON protocol. **Nothing in AEON moves without events.**

## Principles

1. **Events are immutable** — once emitted, an event cannot be modified.
2. **Events define system state** — services react to events instead of calling each other directly.
3. **Deterministic ordering** — every event has `event_id`, `decision_id`, `nonce`, `timestamp`, `payload_hash`, `protocol_version`, `origin_did`, `previous_event_hash`.
4. **Versioned protocol** — `protocol_version` on every event enables safe upgrades and replay across versions.

## Replay safety

Design rule: **replaying the full event stream must rebuild identical kernel state.**

- No dynamic timestamps in state logic; use `event.metadata.timestamp`.
- No floating state outside events; all state derived from the event stream.

## Event types (canonical)

- `SIGNAL_RECEIVED` — signal-ingestion
- `SIGNAL_VERIFIED` — verification → kernel
- `STATE_CHANGED` — kernel → ledger, telemetry, policy-engine
- `POLICY_DECISION` — policy-engine
- `EXECUTION_ELIGIBLE` — kernel
- `EXECUTE_ACTION` — policy-engine → execution-runtime
- `EXECUTION_CONFIRMED` / `EXECUTION_FAILED` — execution-runtime → kernel, ledger, telemetry
- `RESOURCE_ACCOUNTED` — runtime/ledger
- `LEDGER_APPENDED` — ledger
- `TELEMETRY_CAPTURED` — telemetry
- `TIME_TICK` — timer → kernel

## Event contract rules

- **Kernel accepts only:** `SIGNAL_VERIFIED`, `TIME_TICK`, `EXECUTION_CONFIRMED`, `EXECUTION_FAILED`
- **Execution Runtime accepts only:** `EXECUTE_ACTION`
- **Verification layer emits only:** `SIGNAL_VERIFIED`

Use `isKernelAcceptedEventType()`, `isRuntimeAcceptedEventType()`, `isVerificationEmittedType()` at boundaries.

## API

- **Base:** `AEONEventBase`, `EventMetadata`, `PROTOCOL_VERSION`
- **Union:** `AEONEvent` (discriminated on `type`), payload types per event
- **Validation:** `validateEventStructure()`, `validateNonceSequence()`, `validatePayloadHash()`, `validateProtocolVersion()`
- **Examples:** `exampleSignalVerified`, `allExamples`, etc.

## Rust

Rust mirror: `libs/aeon-events`. Same metadata and payload types; `AeonEvent`, `AeonEventPayload`, `kernel_accepted()`, `runtime_accepted()`, `to_json()` / `from_json()`.

## JSON Schema

`schemas/aeon-event.json` — base structure for validation and codegen.
