# AI-QBFT Distributed Consensus
## Production-Grade Byzantine Fault Tolerant Consensus Network

A distributed consensus system implementing the AI-QBFT protocol with **real Dilithium-3 (ML-DSA) post-quantum signatures**, **gRPC networking**, and **f=1 Byzantine fault tolerance**.

## Architecture

```
┌─────────────────────────────────────────────────┐
│                  aiqbft-node                     │
│  ┌──────────┐  ┌──────────┐  ┌───────────────┐ │
│  │ config   │  │ runtime  │  │   main.rs     │ │
│  │ (CLI)    │  │ (loop)   │  │ (bootstrap)   │ │
│  └──────────┘  └────┬─────┘  └───────────────┘ │
│                     │                           │
│         ┌───────────┼───────────┐               │
│         ▼           ▼           ▼               │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐       │
│  │aiqbft-   │ │aiqbft-   │ │aiqbft-   │       │
│  │core      │ │network   │ │crypto    │       │
│  │(state    │ │(gRPC     │ │(Dilithium│       │
│  │ machine) │ │ server/  │ │ -3 PQC)  │       │
│  │          │ │ client)  │ │          │       │
│  └──────────┘ └──────────┘ └──────────┘       │
│         ▲                                      │
│  ┌──────────┐                                  │
│  │aiqbft-   │                                  │
│  │storage   │                                  │
│  │(blocks)  │                                  │
│  └──────────┘                                  │
└─────────────────────────────────────────────────┘
```

## Quick Start: 4-Terminal Consensus

Open 4 terminal windows and run:

```bash
# Build first
cargo build -p aiqbft-node

# Terminal 1 (Node 0)
cargo run -p aiqbft-node -- --id 0 --port 50051 \
  --peers "127.0.0.1:50052,127.0.0.1:50053,127.0.0.1:50054"

# Terminal 2 (Node 1)
cargo run -p aiqbft-node -- --id 1 --port 50052 \
  --peers "127.0.0.1:50051,127.0.0.1:50053,127.0.0.1:50054"

# Terminal 3 (Node 2)
cargo run -p aiqbft-node -- --id 2 --port 50053 \
  --peers "127.0.0.1:50051,127.0.0.1:50052,127.0.0.1:50054"

# Terminal 4 (Node 3)
cargo run -p aiqbft-node -- --id 3 --port 50054 \
  --peers "127.0.0.1:50051,127.0.0.1:50052,127.0.0.1:50053"
```

All 4 nodes should log `🎉 FINALIZED block at height 0` with the same block hash.

## Byzantine Mode

To test Byzantine fault tolerance, run one node with `--malicious`:

```bash
cargo run -p aiqbft-node -- --id 3 --port 50054 \
  --peers "127.0.0.1:50051,127.0.0.1:50052,127.0.0.1:50053" \
  --malicious
```

The malicious node sends invalid Dilithium-3 signatures. The remaining 3 honest nodes (≥ 2f+1) still reach consensus.

## CLI Reference

```
USAGE: aiqbft-node [OPTIONS] --id <ID>

OPTIONS:
  --id <ID>              Node ID (0-indexed, unique)
  --port <PORT>          gRPC listen port [default: 50051]
  --peers <PEERS>        Comma-separated peer addresses
  --malicious            Send invalid signatures (Byzantine testing)
  --data-dir <PATH>      Persistence directory (in-memory if omitted)
```

## Consensus Flow

```
IDLE → T1 → LEADER_ELECTION → T2 → PRE_PREPARE → T3 → PREPARE
                                                         ↓
                              VIEW_CHANGE ← T6 ← timeout │
                                   ↓ T7                   ↓ T4
                              LEADER_ELECTION         COMMIT
                                                         ↓ T5
                                                      FINALIZED → T8 → next round
```

Every message is signed with Dilithium-3 (NIST Level 3, post-quantum).
Every signature is verified before any state transition (RULE 2).
Every block contains a VAIC (Verifiable AI Influence Certificate, RULE 4).

## Metrics

Each node tracks and logs:
- `msgs_recv` — Total consensus messages received
- `msgs_sent` — Total messages broadcast
- `rejected` — Invalid signatures rejected
- `finalized` — Blocks finalized
- Consensus latency in milliseconds

## Tests

```bash
# Unit tests
cargo test -p aiqbft-core
cargo test -p aiqbft-crypto

# Distributed integration tests (spawns 4 processes)
cargo test -p aiqbft-test distributed -- --ignored --nocapture
```
