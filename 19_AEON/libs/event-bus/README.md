# AEON Event Bus

Internal event bus — routing, ordering tiers, replay. Event-first communication; no direct service-to-service calls.

## Principles

1. **Event-first** — Services publish events; no direct calls.
2. **Deterministic routing** — Kernel-related events maintain strict ordering (Tier 1).
3. **Pluggable transport** — InMemoryTransport (dev), NatsTransport (placeholder).
4. **Replay compatibility** — Replay engine bypasses transport; invokes handlers in order.

## Channels

- `kernel.events` — SIGNAL_VERIFIED, STATE_CHANGED, EXECUTION_ELIGIBLE, EXECUTION_CONFIRMED, EXECUTION_FAILED, TIME_TICK, POLICY_DECISION
- `verification.events` — SIGNAL_RECEIVED
- `runtime.events` — EXECUTE_ACTION, RESOURCE_ACCOUNTED
- `telemetry.events` — TELEMETRY_CAPTURED, LEDGER_APPENDED

## Ordering tiers

- **Tier 1** — Kernel critical (strict FIFO per channel).
- **Tier 2** — Telemetry (best-effort).
- **Tier 3** — External gateway (buffered).

## API

- **Transport:** `Transport` interface; `InMemoryTransport`, `NatsTransport` (placeholder).
- **Publisher:** `createEventPublisher(transport)` → `publish(event)`.
- **Subscriber:** `createEventSubscriber(transport)` → `subscribe({ eventType, handler })`.
- **Router:** `validateForPublish`, `routeEvent`, `validateAndRoute`.
- **Replay:** `createReplayEngine()` → `on(eventType, handler)`, `replay(events[])`.

## Example: kernel subscribing to SIGNAL_VERIFIED

See `src/examples/kernel_signal_verified.ts`. Kernel adapter subscribes to SIGNAL_VERIFIED and forwards to kernel; replay engine used for deterministic tests.

## Build

```bash
npm run build
```

Requires `@aeon/event-schema` (peer). No kernel state-machine logic; infrastructure only.
