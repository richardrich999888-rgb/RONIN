# VCP-Core — Verifiable Cognition Protocol v0.2.0

Production implementation of the Verifiable Cognition Protocol.

**Patent Pending** — Vanian Technologies Pvt Ltd.

## Build

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace
```

## Crate Structure

| Crate | Description |
|-------|-------------|
| `vcp-types` | Core type definitions — zero external dependencies |
| `vcp-commitment` | Domain-separated commitment scheme (Section 5) |
| `vcp-canonical` | Canonical Arithmetic Protocol (Section 11) |

## License

Proprietary — Vanian Technologies Private Limited. See LICENSE.txt.
