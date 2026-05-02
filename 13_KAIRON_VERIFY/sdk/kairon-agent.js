/**
 * @kairon/agent — KAIRON Agent Governance SDK
 *
 * Add policy enforcement, audit logging, and drift monitoring
 * to any AI agent in 3 lines.
 *
 * Usage:
 *   import { KaironAgent } from '@kairon/agent';
 *
 *   const kairon = new KaironAgent({ apiKey: 'ktn_live_...' });
 *   const ok = await kairon.checkPolicy('send_email', '/outbox/customer');
 *   if (ok.allowed) { doAction(); await kairon.logAction('send_email', ...); }
 *
 * Works in Node.js 18+ and modern browsers.
 * Falls back gracefully when KAIRON services are unavailable.
 */

const DEFAULT_CONFIG = {
  gatewayUrl: 'http://localhost:8080',
  sentinelUrl: 'http://localhost:8090',
  chronoUrl: 'http://localhost:8084',
  compassUrl: 'http://localhost:8093',
  beaconUrl: 'http://localhost:8096',
  timeoutMs: 5000,
  failOpen: false,       // If true, allow actions when Sentinel is down
  enableAudit: true,     // Log every action to Chrono
  enableDrift: true,     // Monitor behavioral drift via Compass
  enableAlerts: true,    // Report anomalies to Beacon
};

// ── KaironAgent ──────────────────────────────────────────────────────────────

class KaironAgent {
  /**
   * @param {object} config
   * @param {string} config.apiKey      - KAIRON API key ('ktn_live_...' or 'ktn_test_...')
   * @param {string} [config.agentId]   - Agent identifier (e.g., 'agent-cs-v3')
   * @param {string} [config.gatewayUrl] - Gateway URL (default: http://localhost:8080)
   * @param {boolean} [config.failOpen] - Allow actions when Sentinel unreachable
   * @param {object}  [config.delegation] - Delegation context
   * @param {string}  [config.delegation.delegatorId] - User who authorized this agent
   * @param {string}  [config.delegation.delegationId] - Delegation scope ID
   */
  constructor(config = {}) {
    this.config = { ...DEFAULT_CONFIG, ...config };
    this.apiKey = config.apiKey || 'ktn_dev_local';
    this.agentId = config.agentId || `agent-${Date.now()}`;
    this.delegation = config.delegation || null;
    this._actionCount = 0;
    this._denyCount = 0;
    this._warnCount = 0;
    this._counters = {};
    this._driftBuffer = [];
    this._started = Date.now();
  }

  // ── Policy Check (Sentinel) ──────────────────────────────────────────────

  /**
   * Check if an action is permitted by Sentinel policy.
   *
   * @param {string} action     - Action type (e.g., 'send_email', 'api_call', 'db_query')
   * @param {string} resource   - Target resource (e.g., '/api/payments', 'customer@acme.com')
   * @param {object} [context]  - Optional context for policy evaluation
   * @returns {Promise<PolicyVerdict>}
   *
   * @example
   *   const v = await kairon.checkPolicy('send_email', 'customer@acme.com');
   *   if (v.allowed) { sendEmail(); }
   *   if (v.verdict === 'WARN') { console.warn(v.reason); }
   */
  async checkPolicy(action, resource, context = {}) {
    const request = {
      agent_id: this.agentId,
      action_type: action,
      resource: resource,
      context: context,
      delegation: this.delegation,
      timestamp: new Date().toISOString(),
    };

    try {
      const response = await this._fetch(`${this.config.sentinelUrl}/v1/evaluate`, {
        method: 'POST',
        body: JSON.stringify(request),
      });

      const result = await response.json();
      this._actionCount++;

      if (result.verdict === 'DENY') this._denyCount++;
      if (result.verdict === 'WARN') this._warnCount++;

      // Track action for drift detection
      if (this.config.enableDrift) {
        this._driftBuffer.push({ action, resource, timestamp: Date.now() });
        if (this._driftBuffer.length > 100) this._driftBuffer.shift();
      }

      return {
        allowed: result.verdict !== 'DENY',
        verdict: result.verdict,   // 'ALLOW' | 'DENY' | 'WARN'
        reason: result.reason || null,
        cycles: result.cycles || 0,
        policyVersion: result.policy_version || 'unknown',
      };
    } catch (err) {
      // Fail-open or fail-closed based on config
      if (this.config.failOpen) {
        return {
          allowed: true,
          verdict: 'ALLOW',
          reason: `Sentinel unavailable — fail-open enabled (${err.message})`,
          fallback: true,
          cycles: 0,
        };
      }

      return {
        allowed: false,
        verdict: 'DENY',
        reason: `Sentinel unavailable — fail-closed (${err.message})`,
        fallback: true,
        cycles: 0,
      };
    }
  }

  // ── Action Logging (Chrono) ──────────────────────────────────────────────

  /**
   * Log an agent action to the Chrono audit chain.
   *
   * @param {string} action    - Action that was taken
   * @param {string} resource  - Resource that was acted on
   * @param {object} [opts]    - Additional options
   * @param {string} [opts.result]  - 'success' | 'failure' | 'partial'
   * @param {string} [opts.traceId] - Link to an existing trace
   * @param {object} [opts.data]    - Arbitrary data to include in the audit entry
   * @returns {Promise<AuditEntry>}
   *
   * @example
   *   await kairon.logAction('send_email', 'customer@acme.com', {
   *     result: 'success',
   *     data: { subject: 'Refund Confirmation', templateId: 'refund-v2' }
   *   });
   */
  async logAction(action, resource, opts = {}) {
    if (!this.config.enableAudit) {
      return { logged: false, reason: 'audit disabled' };
    }

    const entry = {
      agent_id: this.agentId,
      event: 'agent_action_logged',
      data: {
        action: action,
        resource: resource,
        result: opts.result || 'success',
        trace_id: opts.traceId || null,
        ...opts.data,
      },
      delegation_binding: this.delegation ? {
        delegation_id: this.delegation.delegationId,
        delegatee_id: this.agentId,
      } : null,
      timestamp: new Date().toISOString(),
    };

    try {
      const response = await this._fetch(`${this.config.chronoUrl}/v1/append`, {
        method: 'POST',
        body: JSON.stringify(entry),
      });

      const result = await response.json();
      return {
        logged: true,
        sequence: result.sequence,
        entryHash: result.entry_hash,
        chainHead: result.chain_head,
      };
    } catch (err) {
      // Audit failures should not block agent execution
      console.warn(`[KAIRON] Audit log failed: ${err.message}`);
      return { logged: false, reason: err.message, buffered: true };
    }
  }

  // ── Drift Query (Compass) ───────────────────────────────────────────────

  /**
   * Get the current behavioral drift score for this agent.
   *
   * @returns {Promise<DriftReport>}
   *
   * @example
   *   const drift = await kairon.getDrift();
   *   if (drift.score > 0.7) { console.warn('Agent behavior diverging!'); }
   */
  async getDrift() {
    try {
      const response = await this._fetch(
        `${this.config.compassUrl}/v1/drift/${this.agentId}`
      );
      return await response.json();
    } catch (err) {
      return {
        score: 0,
        status: 'unknown',
        error: err.message,
        localBuffer: this._driftBuffer.length,
      };
    }
  }

  // ── Alert Reporting (Beacon) ─────────────────────────────────────────────

  /**
   * Report an anomaly or incident to Beacon.
   *
   * @param {string} level   - 'critical' | 'warning' | 'info'
   * @param {string} title   - Short description
   * @param {object} [data]  - Details about the anomaly
   * @returns {Promise<void>}
   *
   * @example
   *   await kairon.reportAnomaly('warning', 'Unexpected API response', {
   *     endpoint: '/v1/payments',
   *     statusCode: 500,
   *     retryCount: 3,
   *   });
   */
  async reportAnomaly(level, title, data = {}) {
    if (!this.config.enableAlerts) return;

    try {
      await this._fetch(`${this.config.beaconUrl}/v1/alert`, {
        method: 'POST',
        body: JSON.stringify({
          agent_id: this.agentId,
          level,
          title,
          data,
          timestamp: new Date().toISOString(),
        }),
      });
    } catch (err) {
      console.warn(`[KAIRON] Alert report failed: ${err.message}`);
    }
  }

  // ── Audit Chain Query ──────────────────────────────────────────────────

  /**
   * Get the audit trail for this agent.
   *
   * @param {object} [opts]
   * @param {number} [opts.limit] - Max entries to return (default: 50)
   * @returns {Promise<AuditChain>}
   */
  async getAuditTrail(opts = {}) {
    const limit = opts.limit || 50;
    try {
      const response = await this._fetch(
        `${this.config.chronoUrl}/v1/chain/${this.agentId}?limit=${limit}`
      );
      return await response.json();
    } catch (err) {
      return { entries: [], error: err.message };
    }
  }

  /**
   * Verify the integrity of this agent's audit chain.
   *
   * @returns {Promise<{ valid: boolean, entries: number, brokenAt?: number }>}
   */
  async verifyChain() {
    try {
      const response = await this._fetch(
        `${this.config.chronoUrl}/v1/chain/${this.agentId}/verify`
      );
      return await response.json();
    } catch (err) {
      return { valid: false, entries: 0, error: err.message };
    }
  }

  // ── Stats ──────────────────────────────────────────────────────────────

  /**
   * Get local statistics for this agent session.
   *
   * @returns {{ actions: number, denied: number, warned: number, uptime: number }}
   */
  getStats() {
    return {
      agentId: this.agentId,
      actions: this._actionCount,
      denied: this._denyCount,
      warned: this._warnCount,
      denyRate: this._actionCount > 0
        ? (this._denyCount / this._actionCount * 100).toFixed(1) + '%'
        : '0%',
      uptimeMs: Date.now() - this._started,
      delegation: this.delegation ? this.delegation.delegatorId : null,
    };
  }

  // ── Combined: Check + Execute + Log ────────────────────────────────────

  /**
   * All-in-one: check policy, execute action, log result.
   * This is the "golden path" for agent actions.
   *
   * @param {string} action    - Action type
   * @param {string} resource  - Target resource
   * @param {Function} executeFn - Async function to execute if allowed
   * @param {object} [opts]    - Additional context
   * @returns {Promise<{ allowed: boolean, result?: any, verdict: string }>}
   *
   * @example
   *   const outcome = await kairon.executeGuarded(
   *     'send_email',
   *     'customer@acme.com',
   *     async () => await emailService.send(customer, template),
   *     { delegatedBy: 'user-jane' }
   *   );
   */
  async executeGuarded(action, resource, executeFn, opts = {}) {
    // 1. Policy check
    const verdict = await this.checkPolicy(action, resource, opts);

    if (!verdict.allowed) {
      // Log the denial
      await this.logAction(action, resource, {
        result: 'denied',
        data: { reason: verdict.reason },
      });

      return {
        allowed: false,
        verdict: verdict.verdict,
        reason: verdict.reason,
      };
    }

    // 2. Execute the action
    let result, success;
    try {
      result = await executeFn();
      success = true;
    } catch (err) {
      result = err.message;
      success = false;

      // Report anomaly if action failed
      await this.reportAnomaly('warning', `Action failed: ${action}`, {
        resource,
        error: err.message,
      });
    }

    // 3. Log the result
    await this.logAction(action, resource, {
      result: success ? 'success' : 'failure',
      data: { ...opts, output: success ? 'ok' : result },
    });

    // 4. Check for warnings
    if (verdict.verdict === 'WARN') {
      await this.reportAnomaly('info', `Action warned: ${action}`, {
        resource,
        reason: verdict.reason,
      });
    }

    return {
      allowed: true,
      verdict: verdict.verdict,
      result: success ? result : null,
      error: success ? null : result,
    };
  }

  // ── Internal ───────────────────────────────────────────────────────────

  async _fetch(url, opts = {}) {
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), this.config.timeoutMs);

    try {
      const response = await fetch(url, {
        ...opts,
        headers: {
          'Content-Type': 'application/json',
          'X-API-Key': this.apiKey,
          'X-Kairon-Agent-Id': this.agentId,
          ...(opts.headers || {}),
        },
        signal: controller.signal,
      });

      if (!response.ok) {
        throw new KaironError(response.status, await response.text());
      }

      return response;
    } finally {
      clearTimeout(timeout);
    }
  }
}

// ── Error Class ──────────────────────────────────────────────────────────────

class KaironError extends Error {
  constructor(status, body) {
    super(`KAIRON HTTP ${status}: ${body}`);
    this.name = 'KaironError';
    this.status = status;
    this.body = body;
  }
}

// ── Exports ──────────────────────────────────────────────────────────────────

export { KaironAgent, KaironError };
export default KaironAgent;
