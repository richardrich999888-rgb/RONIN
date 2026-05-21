/**
 * Example: kernel (or kernel adapter) subscribing to SIGNAL_VERIFIED
 *
 * In production, a kernel adapter service subscribes to SIGNAL_VERIFIED,
 * then forwards events to the kernel (e.g. via stdin/stream). This example
 * shows the event-bus subscription pattern; no kernel state-machine logic.
 */

import type { AEONEvent } from "@aeon/event-schema";
import {
  createEventPublisher,
  createEventSubscriber,
  createReplayEngine,
  InMemoryTransport,
} from "../index.js";

// --- Setup: transport + publisher + subscriber ---
const transport = new InMemoryTransport();
const publisher = createEventPublisher(transport);
const subscriber = createEventSubscriber(transport);

// --- Kernel adapter: subscribes to SIGNAL_VERIFIED, would forward to kernel ---
const unsub = subscriber.subscribe({
  eventType: "SIGNAL_VERIFIED",
  handler: async (event: AEONEvent, ack) => {
    if (event.type !== "SIGNAL_VERIFIED") return;
    // In production: forward event to kernel (e.g. write to kernel stdin / RPC).
    console.log("[kernel-adapter] received SIGNAL_VERIFIED", event.metadata.event_id);
    ack(event.metadata.event_id);
  },
});

// --- Publish a SIGNAL_VERIFIED event (e.g. from verification service) ---
const ev: AEONEvent = {
  type: "SIGNAL_VERIFIED",
  metadata: {
    event_id: "evt_1",
    decision_id: "dec_1",
    nonce: 1,
    timestamp: Date.now(),
    payload_hash: "h1",
    protocol_version: "1.0",
    origin_did: "did:key:z6",
    previous_event_hash: "",
  },
  payload: {
    payload_hash: "h1",
    confidence_score: 0.9,
    verification_flag: true as const,
  },
};
publisher.publish(ev);

// --- Replay: same event through replay engine (e.g. for kernel tests) ---
const replayEngine = createReplayEngine();
replayEngine.on("SIGNAL_VERIFIED", (event) => {
  console.log("[replay] SIGNAL_VERIFIED", event.metadata.event_id);
});
replayEngine.replay([ev]);

unsub();
