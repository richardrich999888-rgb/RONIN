# AEON — Docker & Compose

Production-grade images and local stack for the AEON monorepo.

## Architecture (diagram)

```
/*
 * AEON Service Topology (event-driven; no sync RPC into kernel)
 *
 *   signal-ingestion → verification → kernel (Rust) → policy-engine → execution-runtime → telemetry
 *        ↑                  ↑              ↑              ↑                ↑              ↑
 *   Normalized          VERIFIED_     STATE_CHANGED   EXECUTE_ACTION   EXECUTION_*    metrics/traces
 *   signals             EVENT         EXECUTION_      (if ALLOW)
 *                                        ELIGIBLE
 *
 *   kernel: no network port; consumes events via stdin/stream, emits to stdout/stream.
 *   All other services: TypeScript (Node); communicate via event bus (NATS/Kafka).
 */
```

## Images

| Image | Dockerfile | Description |
|-------|------------|-------------|
| `aeon-kernel` | `Dockerfile.kernel` | Rust deterministic kernel; stdin/stdout event stream |
| `aeon-services` | `Dockerfile.services` | Node workspace; run any TS service via CMD override |

## Build (from repo root = aeon/)

```bash
# Kernel (Rust)
docker build -f infra/docker/Dockerfile.kernel -t aeon-kernel .

# Node services
docker build -f infra/docker/Dockerfile.services -t aeon-services .
```

## Run

```bash
# Local stack (event-bus + kernel + execution-runtime)
docker compose -f infra/docker/docker-compose.yml up -d

# Single service
docker run --rm -e NODE_ENV=development aeon-services node services/telemetry/dist/index.js
```

## Constraints

- Kernel container has no exposed ports; I/O is event stream only.
- Services are isolated; shared only libs (common-types, event-schema) inside the services image.
