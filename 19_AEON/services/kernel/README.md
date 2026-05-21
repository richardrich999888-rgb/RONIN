# AEON Kernel (Rust)

Deterministic execution kernel — microkernel for execution decisions. Consumes only verified protocol events; produces deterministic state transitions and execution authorization events. No HTTP, no DB, no async, no randomness.

## Module structure

- **decision_model** — Decision object (immutable fields; only `current_state` mutable).
- **state_machine** — Lifecycle states and allowed transitions (PROPOSED → VALIDATED → ELIGIBLE → EXECUTING → EXECUTED | FAILED).
- **transition_guards** — Guard checks for each transition; policy approval via abstract interface.
- **execution_authority** — Policy approval trait only (policy engine implements externally).
- **kernel_store** — In-memory event-sourced state; idempotency and nonce order per decision_id.
- **kernel_event_handler** — `apply_event(event) -> KernelOutput`; `replay(events) -> KernelStore`.

## Input / output

- **Accepts:** SIGNAL_VERIFIED, TIME_TICK, EXECUTION_CONFIRMED, EXECUTION_FAILED (aeon-events).
- **Emits:** STATE_CHANGED, EXECUTION_ELIGIBLE.
- **Replay:** `replay(events)` rebuilds identical state; no dynamic timestamps in state logic.

## Build and test

```bash
cargo build
cargo test
```

RFC-AEON-0001: Kernel decides **IF** execution may occur. Execution VM decides **HOW**.
