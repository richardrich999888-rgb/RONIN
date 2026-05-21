# KAIRON Agent Governance SDK

> Add policy enforcement, audit logging, and drift monitoring to any AI agent in 3 lines.

## Quick Start

### JavaScript / Node.js 18+

```javascript
import { KaironAgent } from '@kairon/agent';

const kairon = new KaironAgent({
  apiKey: 'ktn_live_...',
  agentId: 'my-agent-v1',
});

// Check policy before every action
const verdict = await kairon.checkPolicy('send_email', 'customer@acme.com');
if (verdict.allowed) {
  await sendEmail(customer, template);
  await kairon.logAction('send_email', 'customer@acme.com', { result: 'success' });
}
```

### LangChain (3 lines)

```javascript
import { KaironLangChainCallback } from '@kairon/agent/langchain';

const agent = new AgentExecutor({
  agent: myAgent,
  tools: [searchTool, emailTool],
  callbacks: [new KaironLangChainCallback({ apiKey: 'ktn_live_...' })]
});
// Every tool call is now policy-checked, audited, and monitored.
```

### CrewAI (3 lines)

```python
from kairon_agent import KaironCrewAIMiddleware

middleware = KaironCrewAIMiddleware(api_key="ktn_live_...")

@middleware.governed
def search_web(query: str) -> str:
    return requests.get(f"https://api.search.com?q={query}").text

# Every call to search_web is now policy-checked and audited.
```

---

## What Happens Under the Hood

```
Your Agent                    KAIRON
    │                           │
    ├── checkPolicy() ─────────►│ Sentinel evaluates bytecode policy
    │◄── ALLOW/DENY/WARN ──────┤
    │                           │
    ├── [execute action] ──────►│
    │                           │
    ├── logAction() ───────────►│ Chrono appends to SHA3-256 hash chain
    │◄── {sequence, hash} ─────┤
    │                           │
    ├── getDrift() ────────────►│ Compass returns CUSUM drift score
    │◄── {score: 0.23} ────────┤
    │                           │
    └── reportAnomaly() ───────►│ Beacon escalates to human
```

## API Reference

### `KaironAgent`

| Method | Purpose | Service |
|--------|---------|---------|
| `checkPolicy(action, resource, context?)` | Sentinel policy check | Sentinel :8090 |
| `logAction(action, resource, opts?)` | Audit trail entry | Chrono :8084 |
| `getDrift()` | Behavioral drift score | Compass :8093 |
| `reportAnomaly(level, title, data?)` | Alert escalation | Beacon :8096 |
| `getAuditTrail(opts?)` | Query audit chain | Chrono :8084 |
| `verifyChain()` | Verify chain integrity | Chrono :8084 |
| `executeGuarded(action, resource, fn)` | Check → execute → log | All |
| `getStats()` | Local session stats | Local |

### Configuration

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `apiKey` | string | `ktn_dev_local` | KAIRON API key |
| `agentId` | string | auto-generated | Agent identifier |
| `failOpen` | boolean | `false` | Allow actions when Sentinel is down |
| `delegation` | object | `null` | `{ delegatorId, delegationId }` |
| `timeoutMs` | number | `5000` | Request timeout |
| `enableAudit` | boolean | `true` | Log actions to Chrono |
| `enableDrift` | boolean | `true` | Monitor drift via Compass |
| `enableAlerts` | boolean | `true` | Report to Beacon |

### Policy Verdicts

| Verdict | Meaning | `allowed` |
|---------|---------|-----------|
| `ALLOW` | Action permitted by policy | `true` |
| `DENY` | Action blocked by policy | `false` |
| `WARN` | Action permitted with warning | `true` |

## Files

```
sdk/
├── kairon-agent.js              # Core governance SDK (JS)
├── ktn.js                       # Content signing SDK (existing)
└── integrations/
    ├── langchain.js             # LangChain callback handler
    └── crewai.py                # CrewAI middleware + Python SDK
```

## Environment Variables

```bash
KAIRON_API_KEY=ktn_live_...
KAIRON_GATEWAY_URL=http://localhost:8080
KAIRON_SENTINEL_URL=http://localhost:8090
KAIRON_CHRONO_URL=http://localhost:8084
KAIRON_COMPASS_URL=http://localhost:8093
KAIRON_BEACON_URL=http://localhost:8096
```
