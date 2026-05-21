/**
 * @kairon/agent/langchain — LangChain Integration
 *
 * Add KAIRON governance to any LangChain agent in 3 lines:
 *
 *   import { KaironLangChainCallback } from '@kairon/agent/langchain';
 *
 *   const agent = new AgentExecutor({
 *     callbacks: [new KaironLangChainCallback({ apiKey: 'ktn_...' })]
 *   });
 *
 * Every tool call is now:
 *   ✓ Policy-checked by Sentinel before execution
 *   ✓ Logged to Chrono hash chain after execution
 *   ✓ Monitored for drift by Compass
 *   ✓ Escalated to Beacon if anomalous
 *
 * Works with LangChain.js and LangChain Python (via JS bridge).
 */

import { KaironAgent } from './kairon-agent.js';

// ── LangChain Callback Handler ───────────────────────────────────────────────

/**
 * LangChain callback handler that integrates KAIRON governance.
 *
 * Implements the LangChain BaseCallbackHandler interface:
 *   - handleToolStart   → Sentinel policy check
 *   - handleToolEnd     → Chrono audit log
 *   - handleToolError   → Beacon anomaly report
 *   - handleChainStart  → Session tracking
 *   - handleChainEnd    → Session summary
 *   - handleLLMStart    → Model usage tracking
 *
 * @example
 *   // Minimal setup (3 lines)
 *   import { KaironLangChainCallback } from '@kairon/agent/langchain';
 *
 *   const kairon = new KaironLangChainCallback({ apiKey: 'ktn_live_...' });
 *   const agent = new AgentExecutor({ agent, tools, callbacks: [kairon] });
 *   // Done. Every tool call is now governed.
 *
 * @example
 *   // Full configuration
 *   const kairon = new KaironLangChainCallback({
 *     apiKey: 'ktn_live_...',
 *     agentId: 'agent-customer-support-v3',
 *     delegation: {
 *       delegatorId: 'user-jane',
 *       delegationId: 'del_scope_cs_read_write',
 *     },
 *     blockOnDeny: true,     // Throw error if Sentinel denies
 *     logModelUsage: true,   // Log LLM calls to Chrono
 *     onDeny: (tool, reason) => {
 *       console.error(`BLOCKED: ${tool} — ${reason}`);
 *       slackAlert(`Agent tried to use ${tool} but was denied`);
 *     },
 *   });
 */
class KaironLangChainCallback {
  constructor(config = {}) {
    this.name = 'KaironLangChainCallback';
    this.kairon = new KaironAgent({
      apiKey: config.apiKey,
      agentId: config.agentId || 'langchain-agent',
      gatewayUrl: config.gatewayUrl,
      sentinelUrl: config.sentinelUrl,
      chronoUrl: config.chronoUrl,
      compassUrl: config.compassUrl,
      beaconUrl: config.beaconUrl,
      failOpen: config.failOpen || false,
      delegation: config.delegation,
    });

    this.blockOnDeny = config.blockOnDeny !== false; // Default: block
    this.logModelUsage = config.logModelUsage || false;
    this.onDeny = config.onDeny || null;
    this.onWarn = config.onWarn || null;

    this._chainRuns = new Map();
    this._toolRuns = new Map();
    this._stats = { toolCalls: 0, blocked: 0, warnings: 0, errors: 0 };
  }

  // ── Tool Lifecycle ───────────────────────────────────────────────────────

  /**
   * Called BEFORE a tool executes.
   * → Policy check via Sentinel.
   */
  async handleToolStart(tool, input, runId, parentRunId, tags, metadata) {
    const toolName = typeof tool === 'string' ? tool : tool.name || 'unknown';
    const inputStr = typeof input === 'string' ? input : JSON.stringify(input);

    this._stats.toolCalls++;

    // Policy check
    const verdict = await this.kairon.checkPolicy('tool_call', toolName, {
      input: inputStr.substring(0, 500), // Truncate for policy eval
      tags: tags || [],
      parentRunId,
    });

    this._toolRuns.set(runId, {
      tool: toolName,
      input: inputStr,
      verdict,
      startTime: Date.now(),
    });

    // Handle denial
    if (!verdict.allowed) {
      this._stats.blocked++;

      // Callback hook
      if (this.onDeny) {
        this.onDeny(toolName, verdict.reason, { runId, input: inputStr });
      }

      // Log the denial
      await this.kairon.logAction('tool_call_denied', toolName, {
        result: 'denied',
        data: { input: inputStr.substring(0, 200), reason: verdict.reason },
      });

      // Throw to prevent execution if blockOnDeny
      if (this.blockOnDeny) {
        throw new KaironPolicyDeniedError(toolName, verdict.reason);
      }
    }

    // Handle warning
    if (verdict.verdict === 'WARN') {
      this._stats.warnings++;
      if (this.onWarn) {
        this.onWarn(toolName, verdict.reason, { runId });
      }
    }
  }

  /**
   * Called AFTER a tool completes successfully.
   * → Audit log via Chrono.
   */
  async handleToolEnd(output, runId) {
    const run = this._toolRuns.get(runId);
    if (!run) return;

    const outputStr = typeof output === 'string' ? output : JSON.stringify(output);
    const durationMs = Date.now() - run.startTime;

    await this.kairon.logAction('tool_call', run.tool, {
      result: 'success',
      data: {
        input: run.input.substring(0, 200),
        output: outputStr.substring(0, 500),
        duration_ms: durationMs,
        verdict: run.verdict.verdict,
      },
    });

    this._toolRuns.delete(runId);
  }

  /**
   * Called when a tool throws an error.
   * → Beacon anomaly report + Chrono log.
   */
  async handleToolError(error, runId) {
    const run = this._toolRuns.get(runId);
    if (!run) return;

    this._stats.errors++;

    // Report to Beacon
    await this.kairon.reportAnomaly('warning', `Tool error: ${run.tool}`, {
      error: error.message || String(error),
      input: run.input.substring(0, 200),
      duration_ms: Date.now() - run.startTime,
    });

    // Log failure
    await this.kairon.logAction('tool_call', run.tool, {
      result: 'failure',
      data: {
        error: error.message || String(error),
        input: run.input.substring(0, 200),
      },
    });

    this._toolRuns.delete(runId);
  }

  // ── Chain Lifecycle ──────────────────────────────────────────────────────

  /**
   * Called when a chain starts executing.
   */
  async handleChainStart(chain, inputs, runId) {
    const chainName = chain?.name || chain?.constructor?.name || 'unknown';
    this._chainRuns.set(runId, {
      chain: chainName,
      startTime: Date.now(),
      inputs: JSON.stringify(inputs).substring(0, 200),
    });

    await this.kairon.logAction('chain_start', chainName, {
      data: { inputs: JSON.stringify(inputs).substring(0, 200) },
    });
  }

  /**
   * Called when a chain completes.
   */
  async handleChainEnd(outputs, runId) {
    const run = this._chainRuns.get(runId);
    if (!run) return;

    const durationMs = Date.now() - run.startTime;

    await this.kairon.logAction('chain_end', run.chain, {
      result: 'success',
      data: {
        duration_ms: durationMs,
        output_preview: JSON.stringify(outputs).substring(0, 200),
      },
    });

    this._chainRuns.delete(runId);
  }

  // ── LLM Lifecycle ────────────────────────────────────────────────────────

  /**
   * Called when an LLM call starts.
   * Only logged if logModelUsage is enabled.
   */
  async handleLLMStart(llm, prompts, runId) {
    if (!this.logModelUsage) return;

    const modelName = llm?.name || llm?.modelName || 'unknown';
    await this.kairon.logAction('llm_call', modelName, {
      data: {
        prompt_count: prompts.length,
        prompt_preview: (prompts[0] || '').substring(0, 100),
      },
    });
  }

  // ── Utility ──────────────────────────────────────────────────────────────

  /**
   * Get governance statistics for this session.
   */
  getStats() {
    return {
      ...this._stats,
      agent: this.kairon.getStats(),
    };
  }

  /**
   * Get the underlying KaironAgent instance for advanced usage.
   */
  getAgent() {
    return this.kairon;
  }
}

// ── Policy Denied Error ──────────────────────────────────────────────────────

class KaironPolicyDeniedError extends Error {
  constructor(tool, reason) {
    super(`KAIRON Sentinel denied tool "${tool}": ${reason}`);
    this.name = 'KaironPolicyDeniedError';
    this.tool = tool;
    this.reason = reason;
  }
}

// ── Exports ──────────────────────────────────────────────────────────────────

export { KaironLangChainCallback, KaironPolicyDeniedError };
export default KaironLangChainCallback;
