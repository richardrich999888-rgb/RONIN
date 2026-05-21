/**
 * @aeon/kernel-adapter — Kernel subprocess bridge
 *
 * Spawns Rust kernel binary; writes AeonEvent JSON lines to stdin,
 * reads STATE_CHANGED / EXECUTION_ELIGIBLE JSON lines from stdout.
 * Kernel is stateless per line; adapter is the process owner.
 */

import { spawn, type ChildProcess } from "node:child_process";
import { createInterface } from "node:readline";
import type { AEONEvent } from "@aeon/event-schema";

export interface KernelOutputLine {
  type: "STATE_CHANGED" | "EXECUTION_ELIGIBLE";
  metadata: unknown;
  payload: unknown;
}

export interface KernelProcessOptions {
  /** Path to aeon-kernel binary (e.g. services/kernel/target/release/aeon-kernel). */
  kernelPath: string;
}

export interface KernelProcess {
  /** Write one event (JSON line) to kernel stdin. */
  writeEvent(event: AEONEvent): void;
  /** Register handler for kernel output lines. */
  onOutput(handler: (line: KernelOutputLine) => void): void;
  /** Kill kernel process. */
  shutdown(): void;
}

export function createKernelProcess(options: KernelProcessOptions): KernelProcess {
  const { kernelPath } = options;
  let proc: ChildProcess | null = null;
  const outputHandlers: ((line: KernelOutputLine) => void)[] = [];

  proc = spawn(kernelPath, [], {
    stdio: ["pipe", "pipe", "pipe"],
    cwd: process.cwd(),
  });

  const rl = createInterface({ input: proc.stdout!, crlfDelay: Infinity });
  rl.on("line", (line) => {
    try {
      const parsed = JSON.parse(line) as KernelOutputLine;
      if (parsed.type === "STATE_CHANGED" || parsed.type === "EXECUTION_ELIGIBLE") {
        for (const h of outputHandlers) h(parsed);
      }
    } catch (_) {
      /* skip malformed lines */
    }
  });

  proc.stderr?.on("data", () => {});
  proc.on("error", () => {});
  proc.on("exit", () => {});

  return {
    writeEvent(event: AEONEvent) {
      if (proc?.stdin?.writable) {
        proc.stdin.write(JSON.stringify(event) + "\n");
      }
    },
    onOutput(handler: (line: KernelOutputLine) => void) {
      outputHandlers.push(handler);
    },
    shutdown() {
      if (proc) {
        proc.kill("SIGTERM");
        proc = null;
      }
    },
  };
}
