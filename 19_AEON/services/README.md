# ÆON Services — Protocol Brain

IP lives here. Each service is a separable subsystem.

**Flow:** SDK → core-kernel → scoring-engine → erl-ledger; oracle-service → execution-engine → zk-verifier. Event-bus for internal messaging.

| Service | Purpose |
|---------|---------|
| core-kernel | Protocol state machine, rules, validators |
| erl-ledger | Causal DAG engine |
| execution-engine | Kinetic contract runtime |
| scoring-engine | Φ math, decay, reputation |
| oracle-service | External truth ingestion |
| zk-verifier | Proof validation gateway |
| identity-service | Agent/user identity, DID, auth |
| event-bus | Internal messaging (Kafka/NATS style) |

**Spec:** [docs/aeon/PRODUCTION_TREE.md](../../docs/aeon/PRODUCTION_TREE.md)
