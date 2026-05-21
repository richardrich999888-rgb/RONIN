# aeon-events (Rust)

Rust mirror of the AEON canonical event schema. Aligns with `libs/event-schema` (TypeScript).

## Wire format

JSON shape: `{ "metadata": {...}, "type": "<EVENT_TYPE>", "payload": {...} }` — same as TypeScript.

## Types

- `EventMetadata` — required on every event (event_id, decision_id, nonce, timestamp, payload_hash, protocol_version, origin_did, previous_event_hash)
- `AeonEvent` — top-level struct with metadata + body
- `AeonEventPayload` — enum of all event variants (tag = "type", content = "payload")

## Contract helpers

- `kernel_accepted(event)` — true iff event is SIGNAL_VERIFIED, TIME_TICK, EXECUTION_CONFIRMED, or EXECUTION_FAILED
- `runtime_accepted(event)` — true iff event is EXECUTE_ACTION

## Serialization

- `AeonEvent::to_json()` / `from_json()` — JSON encoding. Binary: use bincode/cbor on same structs later.

## Replay safety

State logic MUST use `event.metadata.timestamp`; no system time in state transitions. No floating state outside the event stream.
