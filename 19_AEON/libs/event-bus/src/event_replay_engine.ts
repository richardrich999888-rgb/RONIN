/**
 * @aeon/event-bus — Replay engine
 *
 * Replay mode: read events sequentially, bypass transport, simulate live bus.
 * Replay(events[]) → rehydrates services by invoking handlers in order.
 * Kernel tests use this for deterministic replay.
 */

import type { AEONEvent } from "@aeon/event-schema";

export type ReplayHandler = (event: AEONEvent) => void | Promise<void>;

/** Registry: event type → handlers. Replay invokes in subscription order. */
interface ReplayRegistry {
  byType: Map<string, ReplayHandler[]>;
}

function createRegistry(): ReplayRegistry {
  return { byType: new Map() };
}

export interface ReplayEngine {
  /** Register handler for event type (replay only). */
  on(eventType: string, handler: ReplayHandler): () => void;

  /** Replay events sequentially. Bypasses transport; invokes handlers in order. Deterministic. */
  replay(events: AEONEvent[]): void | Promise<void>;
}

export function createReplayEngine(): ReplayEngine {
  const registry = createRegistry();

  return {
    on(eventType: string, handler: ReplayHandler): () => void {
      const list = registry.byType.get(eventType) ?? [];
      list.push(handler);
      registry.byType.set(eventType, list);
      return () => {
        const i = list.indexOf(handler);
        if (i >= 0) list.splice(i, 1);
      };
    },

    async replay(events: AEONEvent[]): Promise<void> {
      for (const event of events) {
        const handlers = registry.byType.get(event.type) ?? [];
        for (const h of handlers) {
          const r = h(event);
          if (r && typeof (r as Promise<unknown>).then === "function") {
            await (r as Promise<void>);
          }
        }
      }
    },
  };
}
