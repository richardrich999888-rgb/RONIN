/**
 * @aeon/event-schema — Example event payloads
 *
 * Canonical examples for tests and documentation. All payloads are
 * deterministic; hashes in metadata are placeholders (replace with
 * actual hash of payload in production).
 */
import type { AEONEvent } from "./events.js";
export declare const exampleSignalReceived: AEONEvent;
export declare const exampleSignalVerified: AEONEvent;
export declare const exampleStateChanged: AEONEvent;
export declare const examplePolicyDecision: AEONEvent;
export declare const exampleExecutionEligible: AEONEvent;
export declare const exampleExecuteAction: AEONEvent;
export declare const exampleExecutionConfirmed: AEONEvent;
export declare const exampleExecutionFailed: AEONEvent;
export declare const exampleResourceAccounted: AEONEvent;
export declare const exampleLedgerAppended: AEONEvent;
export declare const exampleTelemetryCaptured: AEONEvent;
export declare const exampleTimeTick: AEONEvent;
export declare const allExamples: AEONEvent[];
