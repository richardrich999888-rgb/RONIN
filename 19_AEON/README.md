# ÆON: Protocol for Potential Energy (Φ)

**Computable potential:** Φ is a conserved, tradable unit that quantifies entropy-reducing capacity. Minted via Proof-of-Reduction (PoR), decays if unused, executable via kinetic contracts.

**Monorepo (TypeScript + Rust):** Event-driven execution-layer; deterministic kernel (Rust); orchestration services (Node/TS). See [MONOREPO_ARCHITECTURE.md](MONOREPO_ARCHITECTURE.md) for topology. Services: `kernel` (Rust), `signal-ingestion`, `verification`, `policy-engine`, `execution-runtime`, `telemetry`, `ledger` (TS). Libs: `common-types`, `event-schema`, `security`. Apps: `dashboard`. Infra: [infra/docker](infra/docker). No blockchain logic; services isolated; communication via events only.

---

## AEON Execution Kernel Philosophy

AEON is **a deterministic execution substrate that converts verified probabilistic signals into safe automated actions.**

It is **NOT** a blockchain clone, token platform, metaverse framework, or AI model runtime. Every decision reinforces this execution-kernel identity. The kernel is the single trust core: **deterministic**, **side-effect free**, **event-driven**, and **unaware of external APIs**. Probabilistic or heuristic behavior is allowed only **outside** the trust boundary. Inside kernel, policy engine, and VM scheduler: **deterministic only**. Layer separation is non-negotiable: Signal Ingestion → Verification → Kernel → Policy Engine → Execution Runtime → Ledger; Telemetry is read-only. See [docs/aeon/ARCHITECTURE_FOUNDATION.md](docs/aeon/ARCHITECTURE_FOUNDATION.md) for the full foundation and event contracts.

**Production tree:** [docs/aeon/PRODUCTION_TREE.md](docs/aeon/PRODUCTION_TREE.md) — full stack layout and legacy service names (core-kernel, erl-ledger, etc.).

---

## Repo layout (production)

```
aeon/
├── apps/                 # dashboard, explorer, admin-console
├── services/             # Protocol brain (8 services)
│   ├── core-kernel/      # State machine, rules, validators
│   ├── erl-ledger/       # Causal DAG engine
│   ├── execution-engine/ # Kinetic contract runtime
│   ├── scoring-engine/   # Φ math, decay, reputation
│   ├── oracle-service/   # External truth ingestion
│   ├── zk-verifier/      # Proof validation gateway
│   ├── identity-service/ # Agent/user identity
│   └── event-bus/        # Internal messaging
├── node/                 # p2p, sync, consensus-lite, runtime
├── sdk/                  # typescript, python, rust
├── contracts/            # kinetic-vm, templates, examples
├── libs/                 # crypto, math, graph, common-types, logging
├── infra/                # docker, k8s, terraform, monitoring, workflows
├── tests/                # integration, load, simulation, fuzz
├── scripts/              # devnet, migrations, data-seeding
├── docs/                 # protocol, architecture, math, threat-model, patent-notes
└── .github/              # workflows, issue-templates
```

**MVP code** (types, erl, protocol, api, decay) lives at this dir root until refactor into `services/core-kernel`, `services/erl-ledger`, `services/scoring-engine`, `libs/math`.

---

## Scope (MVP)

- **ERL:** In-memory graph ledger of Φ units (Neo4j-ready later).
- **Protocol:** `mint_phi`, `transfer_phi`, `decay_phi`, `execute_kinetic_contract`.
- **API:** Flask REST: `/phi/mint`, `/phi/transfer`, `/phi/decay`, `/phi/execute`, `/phi/decay-all`, `/phi/list`, `/phi/<id>`.
- **Decay:** Exponential Φ(t) = Φ₀·exp(-λt); λ=0.01/day. Run decay via POST `/phi/decay-all` (cron hourly) or `aeon.decay.run_decay_loop(erl, interval_seconds=3600)`.

---

## Run

```bash
cd aeon
pip install -r requirements.txt
python -m aeon.api   # Flask on :5000
```

**Mint:**
```bash
curl -X POST http://localhost:5000/phi/mint -H "Content-Type: application/json" -d '{"owner":"alice","delta_s":10.0}'
```

**Transfer:** `POST /phi/transfer` with `{"phi_id":"...","new_owner":"bob","current_owner":"alice"}`.

**Decay all:** `POST /phi/decay-all` (no body).

**Execute kinetic:** `POST /phi/execute` with `{"phi_id":"...","condition_met":true,"threshold":1.0}`.

---

## Tests

From repo root (so `aeon` package is on path):

```bash
python3 -m pytest tests/unit_aeon/ -v
```

---

## Next (beyond MVP)

- **services/:** Refactor MVP into core-kernel, erl-ledger, scoring-engine; add oracle-service, execution-engine, zk-verifier, identity-service, event-bus.
- **libs/math:** Φ math primitives (decay, scoring) — not inside services.
- **apps/dashboard, explorer, admin-console:** UI layer.
- **contracts/templates:** price-trigger, logistics-automation, governance-release.
