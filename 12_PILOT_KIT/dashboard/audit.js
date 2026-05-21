/**
 * KAIRON Enterprise Dashboard — Audit Explorer Module
 *
 * Simulates Chrono hash chain entries with SHA3-256,
 * delegation bindings (NM-A4), and chain integrity verification.
 * Also handles tab switching, compliance checklist, and report generation.
 */

// ── Audit State ──────────────────────────────────────────────────────────────

const auditState = {
  chainEntries: [],
  chainValid: true,
  delegatedCount: 0,
};

const MAX_CHAIN_ENTRIES = 30;

// ── Chain Entry Generator ────────────────────────────────────────────────────

const CHAIN_EVENTS = [
  { event: 'trust_evaluation', desc: 'Content submitted for trust pipeline evaluation' },
  { event: 'agent_action_logged', desc: 'Agent action recorded in audit chain' },
  { event: 'policy_verdict', desc: 'Sentinel policy verdict applied' },
  { event: 'drift_checkpoint', desc: 'Compass behavioral snapshot stored' },
  { event: 'attestation_added', desc: 'Third-party attestation appended' },
  { event: 'identity_provisioned', desc: 'New agent DID registered via AIP' },
  { event: 'delegation_granted', desc: 'Delegation scope authorized for agent' },
  { event: 'alert_escalated', desc: 'Beacon alert escalated to human review' },
  { event: 'chain_anchored', desc: 'Chain head anchored for temporal proof' },
];

function pseudoHash(input) {
  // Simulated SHA3-256 (deterministic, non-cryptographic for demo)
  let hash = 0;
  for (let i = 0; i < input.length; i++) {
    const char = input.charCodeAt(i);
    hash = ((hash << 5) - hash) + char;
    hash |= 0;
  }
  const hex = Math.abs(hash).toString(16).padStart(8, '0');
  return (hex + hex + hex + hex + hex + hex + hex + hex).substring(0, 64);
}

function generateChainEntry(seq, prevHash) {
  const eventDef = CHAIN_EVENTS[Math.floor(Math.random() * CHAIN_EVENTS.length)];
  const hasDelegation = Math.random() < 0.35;
  const traceId = crypto.randomUUID ? crypto.randomUUID() : `${Date.now()}-${Math.random().toString(36).substr(2, 9)}`;

  const data = {
    trace_id: traceId,
    service: ['gateway', 'sentinel', 'compass', 'chrono', 'aip'][Math.floor(Math.random() * 5)],
    outcome: ['pass', 'pass', 'pass', 'flag', 'pass'][Math.floor(Math.random() * 5)],
  };

  const dataJson = JSON.stringify(data);
  const delegation = hasDelegation ? {
    delegation_id: `del_${Math.random().toString(36).substr(2, 8)}`,
    delegatee_id: `agent-${['cs', 'fin', 'hr', 'mkt', 'data'][Math.floor(Math.random() * 5)]}-v${Math.floor(Math.random() * 3) + 1}`,
  } : null;

  const bindingJson = delegation ? JSON.stringify(delegation) : '';
  const canonical = delegation
    ? `${seq}|${eventDef.event}|${dataJson}|${prevHash}|${bindingJson}`
    : `${seq}|${eventDef.event}|${dataJson}|${prevHash}`;

  const entryHash = pseudoHash(canonical);

  const now = new Date();
  now.setSeconds(now.getSeconds() - (MAX_CHAIN_ENTRIES - seq) * 15);

  return {
    sequence: seq,
    event: eventDef.event,
    event_desc: eventDef.desc,
    data: data,
    data_json: dataJson,
    previous_hash: prevHash,
    entry_hash: entryHash,
    delegation_binding: delegation,
    appended_at: now.toISOString(),
  };
}

// ── Rendering ────────────────────────────────────────────────────────────────

function renderChainIntegrity() {
  const el = document.getElementById('chainIntegrity');
  const text = document.getElementById('chainIntegrityText');
  if (!el) return;

  if (auditState.chainValid) {
    el.className = 'chain-integrity valid';
    text.textContent = `✓ Chain integrity verified — ${auditState.chainEntries.length} entries, SHA3-256 linked, no breaks detected`;
  } else {
    el.className = 'chain-integrity invalid';
    text.textContent = `✗ Chain integrity BROKEN — tamper detected`;
  }
}

function renderAuditKPIs() {
  document.getElementById('chainLength').textContent = auditState.chainEntries.length;
  document.getElementById('delegatedCount').textContent = auditState.delegatedCount;
  document.getElementById('chainBadge').textContent = `${auditState.chainEntries.length} entries`;
  document.getElementById('auditCount').textContent = auditState.chainEntries.length;

  const latest = auditState.chainEntries[auditState.chainEntries.length - 1];
  if (latest) {
    document.getElementById('latestHash').textContent = latest.entry_hash.substring(0, 16) + '…';
  }
}

function renderChainEntries() {
  const container = document.getElementById('chainViewer');
  if (!container) return;

  // Render in reverse order (newest first)
  const entries = [...auditState.chainEntries].reverse();

  container.innerHTML = entries.map((entry, idx) => {
    const time = new Date(entry.appended_at);
    const timeStr = time.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false });
    const dateStr = time.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
    const hasDelegation = !!entry.delegation_binding;
    const entryId = `chain-detail-${entry.sequence}`;

    const linkIcon = idx < entries.length - 1 ? '<div class="chain-link-icon">🔗</div>' : '';

    return `
      ${linkIcon}
      <div class="chain-entry">
        <div class="chain-entry-header" onclick="toggleChainDetail('${entryId}')">
          <div class="chain-entry-left">
            <span class="chain-seq">#${entry.sequence}</span>
            <div>
              <div class="chain-event">${entry.event}${hasDelegation ? ' <span style="color: var(--accent-purple); font-size: 11px;">🔐 delegated</span>' : ''}</div>
              <div class="chain-hash">${entry.entry_hash.substring(0, 20)}…</div>
            </div>
          </div>
          <span class="chain-time">${dateStr} ${timeStr}</span>
        </div>
        <div class="chain-detail" id="${entryId}">
          <div class="chain-detail-row">
            <span class="chain-detail-label">Entry Hash</span>
            <span class="chain-detail-value">${entry.entry_hash}</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Previous Hash</span>
            <span class="chain-detail-value">${entry.previous_hash}</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Data (JSON)</span>
            <span class="chain-detail-value">${entry.data_json}</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Trace ID</span>
            <span class="chain-detail-value">${entry.data.trace_id}</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Service</span>
            <span class="chain-detail-value">${entry.data.service}</span>
          </div>
          ${hasDelegation ? `
          <div class="chain-detail-row">
            <span class="chain-detail-label">Delegation ID</span>
            <span class="chain-detail-value" style="color: var(--accent-purple);">${entry.delegation_binding.delegation_id}</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Delegatee</span>
            <span class="chain-detail-value" style="color: var(--accent-purple);">${entry.delegation_binding.delegatee_id}</span>
          </div>
          ` : ''}
          <div class="chain-detail-row">
            <span class="chain-detail-label">Algorithm</span>
            <span class="chain-detail-value">SHA3-256 (Keccak)</span>
          </div>
          <div class="chain-detail-row">
            <span class="chain-detail-label">Canonical Format</span>
            <span class="chain-detail-value">{seq}|{event}|{data}|{prev_hash}${hasDelegation ? '|{binding}' : ''}</span>
          </div>
        </div>
      </div>
    `;
  }).join('');
}

function toggleChainDetail(id) {
  const el = document.getElementById(id);
  if (el) el.classList.toggle('open');
}

function renderAudit() {
  renderChainIntegrity();
  renderAuditKPIs();
  renderChainEntries();
}

// ── Compliance ───────────────────────────────────────────────────────────────

const EU_CHECKS = [
  { status: 'pass', title: 'AI-generated content marked (Art. 50.2)', desc: 'All synthetic content labeled via KTN envelope origin field' },
  { status: 'pass', title: 'Machine-readable format (Art. 50.2)', desc: 'KTN envelopes are JSON, parseable by any system' },
  { status: 'pass', title: 'Detection mechanism available (Art. 50.2)', desc: 'PRISM + PCE + NECA pipeline provides free verification' },
  { status: 'pass', title: 'Deepfake disclosure (Art. 50.4)', desc: 'Synthetic origin classification surfaces to end users via badge' },
  { status: 'pass', title: 'Audit trail for AI decisions (Art. 12)', desc: 'Chrono hash chain logs every pipeline decision with SHA3-256' },
  { status: 'pass', title: 'Human oversight capability (Art. 14)', desc: 'Sentinel HITL gates for high-risk agent actions' },
  { status: 'partial', title: 'Risk management system (Art. 9)', desc: 'Compass drift detection + Beacon alerting — formal risk register needed' },
  { status: 'pass', title: 'Technical documentation (Art. 11)', desc: 'KTN Protocol Spec + API Reference + Architecture docs' },
];

const INDIA_CHECKS = [
  { status: 'pass', title: 'AI model audit trail (RBI advisory)', desc: 'Lineage service provides training data attestation (NM-T1)' },
  { status: 'pass', title: 'Agent action logging (SEBI circular)', desc: 'Chrono hash chain with delegation binding (NM-A4)' },
  { status: 'pass', title: 'Real-time monitoring (RBI)', desc: 'Compass + Beacon provide continuous behavioral monitoring' },
  { status: 'pass', title: 'Kill switch capability', desc: 'Sentinel EmitDeny + Beacon dead-man switch' },
  { status: 'partial', title: 'Data localization compliance', desc: 'Self-hosted deployment supported — cloud config needed' },
  { status: 'pass', title: 'Explainable decisions', desc: 'Sentinel provides reason strings for every Allow/Deny/Warn' },
];

function renderComplianceChecklists() {
  const euEl = document.getElementById('euChecklist');
  const indiaEl = document.getElementById('indiaChecklist');
  if (!euEl || !indiaEl) return;

  const icons = { pass: '✓', fail: '✗', partial: '◐' };

  euEl.innerHTML = EU_CHECKS.map(c => `
    <li class="compliance-item">
      <span class="compliance-check ${c.status}">${icons[c.status]}</span>
      <div class="compliance-text">
        <strong>${c.title}</strong>
        <span>${c.desc}</span>
      </div>
    </li>
  `).join('');

  indiaEl.innerHTML = INDIA_CHECKS.map(c => `
    <li class="compliance-item">
      <span class="compliance-check ${c.status}">${icons[c.status]}</span>
      <div class="compliance-text">
        <strong>${c.title}</strong>
        <span>${c.desc}</span>
      </div>
    </li>
  `).join('');

  // Compliance score
  const allChecks = [...EU_CHECKS, ...INDIA_CHECKS];
  const passed = allChecks.filter(c => c.status === 'pass').length;
  const partial = allChecks.filter(c => c.status === 'partial').length;
  const total = allChecks.length;
  const score = Math.round(((passed + partial * 0.5) / total) * 100);

  document.getElementById('complianceScore').textContent = `${score}%`;
  document.getElementById('checksPassed').textContent = `${passed}/${total}`;

  // Next audit date
  const nextDate = new Date();
  nextDate.setDate(nextDate.getDate() + 30);
  document.getElementById('nextAudit').textContent = nextDate.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });
}

// ── Tab Switching ────────────────────────────────────────────────────────────

function initTabs() {
  const tabs = document.querySelectorAll('.tab-btn');
  const panels = document.querySelectorAll('.tab-panel');

  tabs.forEach(tab => {
    tab.addEventListener('click', () => {
      const target = tab.dataset.tab;

      tabs.forEach(t => t.classList.remove('active'));
      panels.forEach(p => p.classList.remove('active'));

      tab.classList.add('active');
      document.getElementById(`panel-${target}`).classList.add('active');

      // Re-render active panel
      if (target === 'governance') renderGovernance();
      if (target === 'audit') renderAudit();
      if (target === 'compliance') renderComplianceChecklists();
    });
  });
}

// ── Report Generation ────────────────────────────────────────────────────────

function initReportButton() {
  const btn = document.getElementById('generateReport');
  if (!btn) return;

  btn.addEventListener('click', () => {
    btn.textContent = '⏳ Generating report...';
    btn.disabled = true;

    setTimeout(() => {
      btn.textContent = '✅ Opening report...';
      setTimeout(() => {
        // Open the full compliance report in a new tab
        window.open('compliance-report.html', '_blank');
        btn.textContent = '📄 Generate Compliance Report';
        btn.disabled = false;
      }, 800);
    }, 1200);
  });
}

// ── Seed Audit Data ──────────────────────────────────────────────────────────

function seedAudit() {
  let prevHash = 'GENESIS';
  for (let seq = 1; seq <= MAX_CHAIN_ENTRIES; seq++) {
    const entry = generateChainEntry(seq, prevHash);
    auditState.chainEntries.push(entry);
    if (entry.delegation_binding) auditState.delegatedCount++;
    prevHash = entry.entry_hash;
  }
}

function updateAudit() {
  const seq = auditState.chainEntries.length + 1;
  const prevHash = auditState.chainEntries[auditState.chainEntries.length - 1].entry_hash;
  const entry = generateChainEntry(seq, prevHash);
  auditState.chainEntries.push(entry);
  if (entry.delegation_binding) auditState.delegatedCount++;

  // Only re-render if audit tab is active
  if (document.getElementById('panel-audit').classList.contains('active')) {
    renderAudit();
  }
  // Update tab count
  document.getElementById('auditCount').textContent = auditState.chainEntries.length;
}

// ── Init ─────────────────────────────────────────────────────────────────────

seedAudit();
renderAudit();
renderComplianceChecklists();
initTabs();
initReportButton();

// Add new chain entry every 15 seconds
setInterval(updateAudit, 15000);
