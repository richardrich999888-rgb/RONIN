# KAIRON Core

**Coordination Primitives for Distributed AGI**

This package provides the core CRDT, protocol, and algorithm implementations for KAIRON — the coordination infrastructure for distributed artificial general intelligence systems.

## Installation

```bash
npm install @kairon/core
```

## What's Included

### 🧠 AGI Inference & Cognition

- **Distributed Cognition Cache** - CRDT-synchronized KV cache for LLM inference
- **Cognitive Load Balancer** - Cache-aware request routing with adaptive learning

### 🤖 Embodied AGI & Swarm Control

- **Physical Plausibility Layer** - Bounded-LWW-Register with physics constraints
- **Swarm Intelligence Orchestrator** - Byzantine-tolerant formation assignment
- **AGI Embodiment Coordinator** - Spatial transform CRDT with SLERP

### 🔐 Security & Trust

- **Quantum-Resistant AGI Clock** - PQC-authenticated HLC timestamps
- **AGI Trust Boundary Enforcer** - Cryptographically gated CRDT merge

### 📡 Federated Intelligence

- **Federated Intelligence Sync** - Staleness-bounded gradient CRDT
- **Adaptive Intelligence Mesh** - Divergence-based sync adaptation

## Quick Example

```typescript
import { CacheAwareRouter, createKVCacheState } from '@kairon/core';

// Create distributed cognition cache
const cacheState = createKVCacheState('llama-70b');

// Initialize cache-aware router
const router = new CacheAwareRouter({
  cacheWeight: 0.5,
  loadWeight: 0.3,
  latencyWeight: 0.2
});

// Route inference request intelligently
const decision = router.route({
  requestId: 'req-1',
  inputTokens: [1, 2, 3, 4, 5],
  modelId: 'llama-70b',
  maxNewTokens: 100,
  priority: 1
});

console.log(`Routing to ${decision.targetNode}`);
console.log(`Predicted cache hit: ${decision.predictedCacheHitRatio}`);
```

## Documentation

- [Main README](../README.md)
- [Architecture](../docs/ARCHITECTURE.md)
- [API Reference](../docs/API.md)
- [Build-the-Gaps Roadmap](../docs/BUILD_THE_GAPS.md)

## License

Apache 2.0
