# event-bus — Internal Messaging Backbone

Kafka/NATS style. Decouples services: oracle → execution-engine, execution-engine → erl-ledger.

**Structure (planned):**
```
event-bus/
├── producers/
├── consumers/
└── schema/
```

**Design:** Topic-based; schema for Phi events, oracle events, execution results. Early versions can use in-process or HTTP; scale to message queue later.
