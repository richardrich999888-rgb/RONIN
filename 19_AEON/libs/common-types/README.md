# @aeon/common-types

Shared TypeScript types for AEON protocol: `Decision`, `DecisionState`, `Policy`, identifiers.

- **Consumers:** kernel (via bindings), signal-ingestion, verification, policy-engine, execution-runtime, telemetry.
- **No logic:** types only; no I/O, no side effects.
- **RFC alignment:** RFC-AEON-0001 (Decision), RFC-AEON-0005 (Policy).

Build: `npm run build`. Output: `dist/` (JS + `.d.ts`).
