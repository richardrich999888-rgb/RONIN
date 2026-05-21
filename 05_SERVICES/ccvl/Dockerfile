# kairon-ccvl — workspace-aware multi-stage build
# Build context: kairon/ (monorepo root)

FROM rust:1.88-slim AS builder
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY Cargo.toml ./
COPY contracts/Cargo.toml    contracts/
COPY services/gateway/Cargo.toml services/gateway/
COPY services/aip/Cargo.toml     services/aip/
COPY services/ccvl/Cargo.toml    services/ccvl/
COPY services/vcp/Cargo.toml     services/vcp/
COPY services/chrono/Cargo.toml  services/chrono/
COPY services/pce/Cargo.toml     services/pce/

RUN mkdir -p contracts \
    && printf '// stub\n' > contracts/types.rs \
    && for svc in gateway aip ccvl vcp chrono pce; do \
         mkdir -p services/${svc}/src; \
         echo 'fn main(){}' > services/${svc}/src/main.rs; \
       done
RUN cargo build --release -p kairon-ccvl

COPY contracts/types.rs       contracts/types.rs
COPY services/ccvl/src/       services/ccvl/src/
RUN touch services/ccvl/src/main.rs && cargo build --release -p kairon-ccvl

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y ca-certificates curl && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/kairon-ccvl /usr/local/bin/kairon-ccvl
EXPOSE 8082
HEALTHCHECK --interval=10s --timeout=5s --retries=3 CMD curl -sf http://localhost:8082/health || exit 1
CMD ["kairon-ccvl"]
