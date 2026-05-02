# AEON — Install & Dependencies

## Prerequisites

- **Node.js** ≥ 20
- **npm** (bundled with Node) — workspaces used for monorepo
- **Rust** (for kernel + aeon-events): [rustup](https://rustup.rs)
- **Python 3** (optional, for legacy MVP API): `pip3` or `python3 -m pip`

## 1. Node / TypeScript (monorepo)

From repo root **aeon/**:

```bash
cd aeon
npm install
```

This installs and links all workspaces (libs + services + apps). Peer deps use `*` so npm resolves workspace packages.

Build order (libs first, then services, then apps):

```bash
npm run build:libs      # common-types, event-schema, security, event-bus
npm run build:services # execution-runtime, signal-ingestion, verification, policy-engine, telemetry, ledger
npm run build:apps     # dashboard
# or
npm run build          # all workspaces that define build
```

## 2. Rust (kernel + event schema)

Kernel and event schema (Rust) are built with Cargo:

```bash
# Kernel
cd aeon/services/kernel
cargo build --release
cargo test

# Event schema (Rust mirror)
cd aeon/libs/aeon-events
cargo build
cargo test
```

## 3. Python (optional — legacy MVP)

Only needed for the Flask API (api.py, decay, etc.):

```bash
cd aeon
pip3 install -r requirements.txt
# or
python3 -m pip install -r requirements.txt
```

## 4. Directories

Key layout (no extra dirs required to create):

- `libs/` — common-types, event-schema, security, event-bus, aeon-events (Rust)
- `services/` — kernel (Rust), execution-runtime, signal-ingestion, verification, policy-engine, telemetry, ledger (TS)
- `apps/` — dashboard (TS)
- `infra/docker/` — Dockerfiles, compose
- `docs/aeon/` — architecture, event model, what’s next, install

## Troubleshooting

- **npm: “Cannot find module '@aeon/event-schema'”** — Run `npm install` from **aeon/** (monorepo root), then `npm run build:libs` so event-schema is built before services that depend on it.
- **Rust: “aeon-events not found”** — Build kernel from `aeon/services/kernel`; it depends on `aeon/libs/aeon-events` via path in Cargo.toml.
- **Python: “No module named 'flask'”** — Run `pip3 install -r requirements.txt` from **aeon/**.
