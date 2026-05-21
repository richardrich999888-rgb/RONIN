# kairon-gateway — workspace-aware multi-stage build
# Build context: kairon/ (monorepo root, set in docker-compose.yml)

FROM rust:1.88-slim AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy workspace manifest and all crate manifests so cargo can resolve deps.
# Actual source is copied after so the dep-compile layer is cached.
COPY Cargo.toml ./
COPY contracts/Cargo.toml   contracts/
COPY services/gateway/Cargo.toml services/gateway/

# Stub sources for every workspace member so `cargo build` resolves.
RUN mkdir -p contracts \
    && printf '// stub\n' > contracts/types.rs \
    && mkdir -p services/gateway/src \
    && echo 'fn main(){}' > services/gateway/src/main.rs \
    && for svc in aip ccvl vcp chrono pce; do \
         mkdir -p services/${svc}/src; \
         echo 'fn main(){}' > services/${svc}/src/main.rs; \
       done

# Fake Cargo.toml stubs for non-gateway services (workspace requires them)
COPY services/aip/Cargo.toml    services/aip/
COPY services/ccvl/Cargo.toml   services/ccvl/
COPY services/vcp/Cargo.toml    services/vcp/
COPY services/chrono/Cargo.toml services/chrono/
COPY services/pce/Cargo.toml    services/pce/

# Pre-compile all dependencies (cached until any Cargo.toml changes)
RUN cargo build --release -p kairon-gateway

# Copy real source and recompile only the changed binary
COPY contracts/types.rs        contracts/types.rs
COPY services/gateway/src/     services/gateway/src/
RUN touch services/gateway/src/main.rs && cargo build --release -p kairon-gateway

# ── Runtime image ─────────────────────────────────────────────────────────────
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/kairon-gateway /usr/local/bin/kairon-gateway
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=5s --retries=3 CMD curl -sf http://localhost:8080/health || exit 1
CMD ["kairon-gateway"]
