# AEON E2E — Single-node pipeline

One process runs the full pipeline: signal → SIGNAL_RECEIVED → SIGNAL_VERIFIED → kernel → STATE_CHANGED + EXECUTION_ELIGIBLE → policy EXECUTE_ACTION → runtime → EXECUTION_CONFIRMED.

## Prereqs

1. **Kernel binary** (Rust): from repo root (aeon/):
   ```bash
   cd services/kernel && cargo build --release && cd ../..
   ```
2. **Libs + services**:
   ```bash
   npm run build:libs && npm run build:services
   ```

## Run

From aeon/ (monorepo root):

```bash
npm run build -w @aeon/e2e && npm run run -w @aeon/e2e
```

Or from apps/e2e:

```bash
npm run e2e
```

E2E passes if EXECUTION_CONFIRMED is received within 5s after ingest.
