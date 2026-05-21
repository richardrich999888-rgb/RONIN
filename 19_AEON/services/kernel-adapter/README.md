# @aeon/kernel-adapter (TS)

Bridges event bus to Rust kernel. Subscribes to SIGNAL_VERIFIED; feeds kernel stdin; publishes STATE_CHANGED / EXECUTION_ELIGIBLE from kernel stdout to bus.

## Usage

```ts
import { InMemoryTransport } from "@aeon/event-bus";
import { createKernelAdapter } from "@aeon/kernel-adapter";

const transport = new InMemoryTransport();
const adapter = createKernelAdapter({
  transport,
  kernelPath: "/path/to/aeon-kernel", // optional; default: services/kernel/target/release/aeon-kernel
});
adapter.start();
// ... later
await adapter.shutdown();
```

## Requirements

- Rust kernel built: `cd services/kernel && cargo build --release`
- Shared transport passed from orchestrator so verification, policy-engine, etc. use the same bus.

## Build

```bash
npm run build
```
