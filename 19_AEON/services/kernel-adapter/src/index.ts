/**
 * @aeon/kernel-adapter
 *
 * Subscribes to SIGNAL_VERIFIED (and optionally TIME_TICK, EXECUTION_CONFIRMED, EXECUTION_FAILED).
 * Feeds events to kernel process stdin; reads kernel stdout; publishes STATE_CHANGED / EXECUTION_ELIGIBLE to bus.
 * Does not modify kernel logic; bridge only.
 */

import type { Transport } from "@aeon/event-bus";
import { createEventPublisher, createEventSubscriber } from "@aeon/event-bus";
import type { AEONEvent } from "@aeon/event-schema";
import { createKernelProcess } from "./kernel_process.js";
import { join } from "node:path";

export interface KernelAdapterOptions {
  /** Shared event bus transport (same as verification, policy-engine, etc.). */
  transport: Transport;
  /** Path to aeon-kernel binary. Default: services/kernel/target/release/aeon-kernel from cwd. */
  kernelPath?: string;
}

export function createKernelAdapter(options: KernelAdapterOptions): {
  start: () => void;
  shutdown: () => Promise<void>;
} {
  const kernelPath =
    options.kernelPath ??
    join(process.cwd(), "services", "kernel", "target", "release", "aeon-kernel");
  const publisher = createEventPublisher(options.transport);
  const subscriber = createEventSubscriber(options.transport);
  const kernel = createKernelProcess({ kernelPath });

  kernel.onOutput((line) => {
    const event = line as unknown as AEONEvent;
    try {
      publisher.publish(event);
    } catch (_) {}
  });

  subscriber.subscribe({
    eventType: "SIGNAL_VERIFIED",
    handler: (event: AEONEvent, ack) => {
      kernel.writeEvent(event);
      ack(event.metadata.event_id);
    },
  });

  return {
    start() {
      /* subscriber is active; kernel process running */
    },
    async shutdown() {
      kernel.shutdown();
    },
  };
}

export { createKernelProcess } from "./kernel_process.js";
export type { KernelProcess, KernelOutputLine, KernelProcessOptions } from "./kernel_process.js";
