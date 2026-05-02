/**
 * KAIRON Enterprise Dashboard — Agent Governance Module
 *
 * Simulates Sentinel policy enforcement, Compass drift detection,
 * and Beacon alert feed with realistic mock data.
 */

// ── Governance State ─────────────────────────────────────────────────────────

const govState = {
  allowCount: 0,
  denyCount: 0,
  warnCount: 0,
  agentActions: [],
  driftScores: [],
  alerts: [],
  driftCurrent: 0,
};

const MAX_AGENT_ACTIONS = 20;
const MAX_DRIFT_POINTS = 60;

// ── Agent Action Generator ───────────────────────────────────────────────────

const AGENTS = [
  { id: 'agent-cs-v3', name: 'Customer Support', icon: '💬' },
  { id: 'agent-fin-v2', name: 'Finance Ops', icon: '💰' },
  { id: 'agent-hr-v1', name: 'HR Assistant', icon: '👥' },
  { id: 'agent-mkt-v2', name: 'Marketing', icon: '📊' },
  { id: 'agent-data-v1', name: 'Data Pipeline', icon: '🔄' },
];

const ACTIONS = [
  { action: 'send_email', resources: ['customer@acme.com', 'vendor@supply.co', 'internal-team@corp.com'] },
  { action: 'api_call', resources: ['POST /v1/payments', 'GET /v1/users', 'PUT /v1/orders/cancel'] },
  { action: 'db_query', resources: ['SELECT * FROM customers', 'UPDATE accounts SET', 'DELETE FROM logs'] },
  { action: 'file_access', resources: ['/data/reports/q1.csv', '/secrets/api_keys.json', '/docs/policy.pdf'] },
  { action: 'external_request', resources: ['https://api.stripe.com/charges', 'https://slack.com/api/chat', 'https://openai.com/v1/chat'] },
];

const DELEGATORS = ['user-jane', 'user-raj', 'user-sarah', 'system-cron', 'user-admin'];

const DENY_REASONS = [
  'Blocked: access to /secrets/* prohibited by policy sentinel-core-v2',
  'Denied: DELETE operations require admin-level delegation',
  'Blocked: external API calls exceed rate limit (50/hr)',
  'Denied: payment actions require human-in-the-loop approval',
  'Blocked: PII access without data-access scope',
];

const WARN_REASONS = [
  'Warning: approaching rate limit (42/50 calls this hour)',
  'Caution: action outside normal operating hours',
  'Notice: unusual resource pattern detected',
  'Warning: delegation chain depth exceeds recommended limit',
];

function generateAgentAction(index) {
  const agent = AGENTS[Math.floor(Math.random() * AGENTS.length)];
  const actionDef = ACTIONS[Math.floor(Math.random() * ACTIONS.length)];
  const resource = actionDef.resources[Math.floor(Math.random() * actionDef.resources.length)];
  const delegator = DELEGATORS[Math.floor(Math.random() * DELEGATORS.length)];

  // Verdict distribution: 72% allow, 18% deny, 10% warn
  const roll = Math.random() * 100;
  let verdict, reason;
  if (roll < 72) {
    verdict = 'ALLOW';
    reason = null;
  } else if (roll < 90) {
    verdict = 'DENY';
    reason = DENY_REASONS[Math.floor(Math.random() * DENY_REASONS.length)];
  } else {
    verdict = 'WARN';
    reason = WARN_REASONS[Math.floor(Math.random() * WARN_REASONS.length)];
  }

  const now = new Date();
  now.setSeconds(now.getSeconds() - index * 8);

  return {
    agent_id: agent.id,
    agent_name: agent.name,
    agent_icon: agent.icon,
    action: actionDef.action,
    resource: resource,
    verdict: verdict,
    reason: reason,
    delegated_by: delegator,
    timestamp: now.toISOString(),
    cycles: Math.floor(Math.random() * 200) + 10,
  };
}

// ── Drift Simulation ─────────────────────────────────────────────────────────

function generateDriftScore() {
  // CUSUM-style drift with occasional spikes
  const noise = (Math.random() - 0.5) * 0.08;
  const spike = Math.random() < 0.05 ? (Math.random() * 0.4) : 0;
  govState.driftCurrent = Math.max(0, Math.min(1, govState.driftCurrent + noise + spike));

  // Mean reversion
  govState.driftCurrent *= 0.97;

  return govState.driftCurrent;
}

// ── Alert Generator ──────────────────────────────────────────────────────────

const ALERT_TEMPLATES = [
  { level: 'critical', title: 'Policy violation — {agent}', desc: 'Attempted access to restricted resource. Action blocked by Sentinel.' },
  { level: 'critical', title: 'Kill switch triggered — {agent}', desc: 'Dead-man interval exceeded. Agent suspended by Beacon.' },
  { level: 'warning', title: 'Drift detected — {agent}', desc: 'Compass CUSUM statistic exceeded threshold (Δ={drift}).' },
  { level: 'warning', title: 'Rate limit approaching — {agent}', desc: 'Agent at 85% of hourly API call budget.' },
  { level: 'info', title: 'Agent registered — {agent}', desc: 'New agent identity provisioned via AIP. DID assigned.' },
  { level: 'info', title: 'Policy updated — sentinel-core-v2', desc: 'Bytecode recompiled. 12 rules active, 3 modified.' },
];

function generateAlert() {
  const template = ALERT_TEMPLATES[Math.floor(Math.random() * ALERT_TEMPLATES.length)];
  const agent = AGENTS[Math.floor(Math.random() * AGENTS.length)];
  return {
    level: template.level,
    title: template.title.replace('{agent}', agent.name),
    desc: template.desc.replace('{drift}', govState.driftCurrent.toFixed(3)),
    timestamp: new Date().toISOString(),
  };
}

// ── Rendering ────────────────────────────────────────────────────────────────

function formatNum(n) {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1) + 'M';
  if (n >= 1_000) return (n / 1_000).toFixed(1) + 'K';
  return n.toLocaleString();
}

function renderGovernanceKPIs() {
  const total = govState.allowCount + govState.denyCount + govState.warnCount;
  document.getElementById('govAllowed').textContent = formatNum(govState.allowCount);
  document.getElementById('govAllowedSub').textContent = total > 0
    ? `${((govState.allowCount / total) * 100).toFixed(1)}% of actions`
    : '--';

  document.getElementById('govDenied').textContent = formatNum(govState.denyCount);
  document.getElementById('govDeniedSub').textContent = total > 0
    ? `${((govState.denyCount / total) * 100).toFixed(1)}% blocked`
    : '--';

  document.getElementById('govDrift').textContent = govState.driftCurrent.toFixed(3);
  const driftBadge = document.getElementById('driftStatus');
  if (govState.driftCurrent > 0.7) {
    driftBadge.textContent = '⚠️ ALERT';
    driftBadge.className = 'card-badge red';
  } else if (govState.driftCurrent > 0.4) {
    driftBadge.textContent = 'Elevated';
    driftBadge.className = 'card-badge amber';
  } else {
    driftBadge.textContent = 'Stable';
    driftBadge.className = 'card-badge green';
  }

  const activeAlerts = govState.alerts.filter(a => a.level === 'critical' || a.level === 'warning').length;
  document.getElementById('govAlerts').textContent = activeAlerts;
  document.getElementById('govAlertsSub').textContent = `${govState.alerts.filter(a => a.level === 'critical').length} critical`;
  document.getElementById('alertBadge').textContent = `${activeAlerts} active`;
}

function renderSentinelBars() {
  const total = govState.allowCount + govState.denyCount + govState.warnCount;
  if (total === 0) return;

  const bars = [
    { label: 'ALLOW', count: govState.allowCount, pct: (govState.allowCount / total) * 100, cls: 'allow' },
    { label: 'DENY', count: govState.denyCount, pct: (govState.denyCount / total) * 100, cls: 'deny' },
    { label: 'WARN', count: govState.warnCount, pct: (govState.warnCount / total) * 100, cls: 'warn' },
  ];

  document.getElementById('sentinelBars').innerHTML = bars.map(b => `
    <div class="verdict-row">
      <span class="verdict-label">${b.label}</span>
      <div class="verdict-bar-track">
        <div class="verdict-bar-fill ${b.cls}" style="width: ${b.pct}%">${b.pct.toFixed(1)}%</div>
      </div>
      <span class="verdict-count">${formatNum(b.count)}</span>
    </div>
  `).join('');
}

function renderDriftChart() {
  const canvas = document.getElementById('driftCanvas');
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  const rect = canvas.parentElement.getBoundingClientRect();
  canvas.width = rect.width * 2;
  canvas.height = rect.height * 2;
  ctx.scale(2, 2);

  const w = rect.width;
  const h = rect.height;

  ctx.clearRect(0, 0, w, h);

  if (govState.driftScores.length < 2) return;

  // Draw grid
  ctx.strokeStyle = 'rgba(255,255,255,0.04)';
  ctx.lineWidth = 1;
  for (let i = 0; i < 5; i++) {
    const y = (i / 4) * h;
    ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(w, y); ctx.stroke();
  }

  // Draw threshold line
  const threshY = h * 0.3;
  ctx.strokeStyle = 'rgba(248,113,113,0.3)';
  ctx.setLineDash([4, 4]);
  ctx.beginPath(); ctx.moveTo(0, threshY); ctx.lineTo(w, threshY); ctx.stroke();
  ctx.setLineDash([]);

  // Draw drift line
  const gradient = ctx.createLinearGradient(0, 0, w, 0);
  gradient.addColorStop(0, '#6385ff');
  gradient.addColorStop(0.5, '#38bdf8');
  gradient.addColorStop(1, govState.driftCurrent > 0.5 ? '#f87171' : '#34d399');

  ctx.strokeStyle = gradient;
  ctx.lineWidth = 2;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  ctx.beginPath();

  const step = w / (MAX_DRIFT_POINTS - 1);
  govState.driftScores.forEach((score, i) => {
    const x = i * step;
    const y = h - (score * h);
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  });
  ctx.stroke();

  // Draw fill
  const fillGrad = ctx.createLinearGradient(0, 0, 0, h);
  fillGrad.addColorStop(0, 'rgba(99,133,255,0.15)');
  fillGrad.addColorStop(1, 'rgba(99,133,255,0)');

  ctx.lineTo(w, h);
  ctx.lineTo(0, h);
  ctx.closePath();
  ctx.fillStyle = fillGrad;
  ctx.fill();

  // Draw current point
  const lastX = (govState.driftScores.length - 1) * step;
  const lastY = h - (govState.driftCurrent * h);
  ctx.beginPath();
  ctx.arc(lastX, lastY, 4, 0, Math.PI * 2);
  ctx.fillStyle = govState.driftCurrent > 0.5 ? '#f87171' : '#34d399';
  ctx.fill();
  ctx.strokeStyle = 'white';
  ctx.lineWidth = 1.5;
  ctx.stroke();
}

function renderAlertFeed() {
  const container = document.getElementById('alertFeed');
  if (!container) return;

  const icons = { critical: '🔴', warning: '🟡', info: '🔵' };

  container.innerHTML = govState.alerts.slice(0, 10).map(a => {
    const time = new Date(a.timestamp);
    const timeStr = time.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false });
    return `
      <div class="alert-item ${a.level}">
        <span class="alert-icon">${icons[a.level]}</span>
        <div class="alert-content">
          <div class="alert-title">${a.title}</div>
          <div class="alert-desc">${a.desc}</div>
        </div>
        <span class="alert-time">${timeStr}</span>
      </div>
    `;
  }).join('') || '<div style="text-align:center; padding: 30px; color: var(--text-dim);">No alerts — all agents operating within policy</div>';
}

function renderAgentActions() {
  const tbody = document.getElementById('agentActionsBody');
  if (!tbody) return;

  tbody.innerHTML = govState.agentActions.map(a => {
    const time = new Date(a.timestamp);
    const timeStr = time.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false });
    const verdictCls = a.verdict.toLowerCase();
    const reasonText = a.reason ? `<span style="color: var(--text-dim)">${a.reason.substring(0, 50)}${a.reason.length > 50 ? '…' : ''}</span>` : '<span class="dim">—</span>';

    return `<tr>
      <td><span style="font-size: 12px;">${a.agent_icon} ${a.agent_name}</span></td>
      <td><span class="mono">${a.action}</span></td>
      <td><span class="mono" title="${a.resource}">${a.resource.substring(0, 28)}${a.resource.length > 28 ? '…' : ''}</span></td>
      <td><span class="chip ${verdictCls}">${a.verdict}</span></td>
      <td>${reasonText}</td>
      <td><span class="mono">${a.delegated_by}</span></td>
      <td><span class="dim">${timeStr}</span></td>
    </tr>`;
  }).join('');
}

function renderGovernance() {
  renderGovernanceKPIs();
  renderSentinelBars();
  renderDriftChart();
  renderAlertFeed();
  renderAgentActions();

  // Update tab count
  const total = govState.allowCount + govState.denyCount + govState.warnCount;
  document.getElementById('governanceCount').textContent = formatNum(total);
}

// ── Seed + Update ────────────────────────────────────────────────────────────

function seedGovernance() {
  // Seed agent actions
  for (let i = MAX_AGENT_ACTIONS - 1; i >= 0; i--) {
    const action = generateAgentAction(i);
    govState.agentActions.push(action);
    switch (action.verdict) {
      case 'ALLOW': govState.allowCount++; break;
      case 'DENY': govState.denyCount++; break;
      case 'WARN': govState.warnCount++; break;
    }
  }

  // Historical multiplier
  const mult = 35 + Math.floor(Math.random() * 20);
  govState.allowCount *= mult;
  govState.denyCount *= mult;
  govState.warnCount *= mult;

  // Seed drift scores
  govState.driftCurrent = 0.15 + Math.random() * 0.1;
  for (let i = 0; i < MAX_DRIFT_POINTS; i++) {
    govState.driftScores.push(generateDriftScore());
  }

  // Seed alerts
  for (let i = 0; i < 5; i++) {
    govState.alerts.unshift(generateAlert());
  }
}

function updateGovernance() {
  // New agent action
  const action = generateAgentAction(0);
  govState.agentActions.unshift(action);
  if (govState.agentActions.length > MAX_AGENT_ACTIONS) govState.agentActions.pop();

  switch (action.verdict) {
    case 'ALLOW': govState.allowCount++; break;
    case 'DENY': govState.denyCount++; break;
    case 'WARN': govState.warnCount++; break;
  }

  // Drift update
  govState.driftScores.push(generateDriftScore());
  if (govState.driftScores.length > MAX_DRIFT_POINTS) govState.driftScores.shift();

  // Occasional new alert
  if (Math.random() < 0.15) {
    govState.alerts.unshift(generateAlert());
    if (govState.alerts.length > 20) govState.alerts.pop();
  }

  renderGovernance();
}

// ── Init ─────────────────────────────────────────────────────────────────────

seedGovernance();
renderGovernance();
setInterval(updateGovernance, 5000);
