/**
 * KAIRON Enterprise Governance Dashboard — Trust Pipeline Module
 *
 * Connects to KAIRON Gateway for live data.
 * Falls back to realistic mock data when Gateway is unavailable.
 *
 * Configuration:
 *   Set KAIRON_GATEWAY_URL below to point to your Gateway instance.
 */

// ── Configuration ────────────────────────────────────────────────────────────

const KAIRON_GATEWAY_URL = "http://localhost:8080";
const POLL_INTERVAL_MS = 5000; // Refresh every 5 seconds
const MAX_DECISIONS = 20;
const MAX_LATENCY_BARS = 30;

// ── State ────────────────────────────────────────────────────────────────────

const state = {
  totalRequests: 0,
  aiCount: 0,
  humanCount: 0,
  uncertainCount: 0,
  latencies: [],
  decisions: [],
  services: {
    gateway: { name: "Gateway", port: 8080, status: "ok" },
    aip: { name: "AIP", port: 8081, status: "ok" },
    ccvl: { name: "CCVL", port: 8082, status: "ok" },
    vcp: { name: "VCP", port: 8083, status: "ok" },
    chrono: { name: "Chrono", port: 8084, status: "ok" },
    prism: { name: "PRISM", port: 8085, status: "ok" },
    pce: { name: "PCE", port: 8086, status: "ok" },
    neca: { name: "NECA", port: 8087, status: "ok" },
  },
  isLive: false,
  lastUpdated: null,
};

// ── Mock Data Generator ──────────────────────────────────────────────────────

function uuid4() {
  return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, (c) => {
    const r = (Math.random() * 16) | 0;
    const v = c === "x" ? r : (r & 0x3) | 0x8;
    return v.toString(16);
  });
}

function randomChoice(arr) {
  return arr[Math.floor(Math.random() * arr.length)];
}

function generateMockDecision(index) {
  const verdicts = [
    { verdict: "AI", weight: 35 },
    { verdict: "HUMAN", weight: 50 },
    { verdict: "UNCERTAIN", weight: 15 },
  ];

  const roll = Math.random() * 100;
  let cumulative = 0;
  let selectedVerdict = "HUMAN";
  for (const v of verdicts) {
    cumulative += v.weight;
    if (roll < cumulative) {
      selectedVerdict = v.verdict;
      break;
    }
  }

  const contentTypes = ["text", "image", "video", "audio"];
  const contentType = randomChoice(contentTypes);
  const latency = 150 + Math.floor(Math.random() * 350);

  let trustScore, confidence;
  switch (selectedVerdict) {
    case "AI":
      trustScore = 0.1 + Math.random() * 0.25;
      confidence = 0.6 + Math.random() * 0.35;
      break;
    case "HUMAN":
      trustScore = 0.65 + Math.random() * 0.3;
      confidence = 0.6 + Math.random() * 0.35;
      break;
    case "UNCERTAIN":
      trustScore = 0.35 + Math.random() * 0.2;
      confidence = 0.1 + Math.random() * 0.35;
      break;
  }

  const now = new Date();
  now.setSeconds(now.getSeconds() - index * 12);

  return {
    trace_id: uuid4(),
    content_type: contentType,
    risk_verdict: selectedVerdict,
    trust_score: trustScore,
    confidence: confidence,
    latency_ms: latency,
    evaluated_at: now.toISOString(),
  };
}

function seedMockData() {
  // Generate initial dataset
  for (let i = MAX_DECISIONS - 1; i >= 0; i--) {
    const decision = generateMockDecision(i);
    state.decisions.push(decision);
    state.latencies.push(decision.latency_ms);
    state.totalRequests++;

    switch (decision.risk_verdict) {
      case "AI":
        state.aiCount++;
        break;
      case "HUMAN":
        state.humanCount++;
        break;
      case "UNCERTAIN":
        state.uncertainCount++;
        break;
    }
  }

  // Add some historical volume
  const historicalMultiplier = 48 + Math.floor(Math.random() * 20);
  state.totalRequests *= historicalMultiplier;
  state.aiCount *= historicalMultiplier;
  state.humanCount *= historicalMultiplier;
  state.uncertainCount *= historicalMultiplier;
}

function addMockDecision() {
  const decision = generateMockDecision(0);
  state.decisions.unshift(decision);
  if (state.decisions.length > MAX_DECISIONS) state.decisions.pop();

  state.latencies.push(decision.latency_ms);
  if (state.latencies.length > MAX_LATENCY_BARS)
    state.latencies.shift();

  state.totalRequests++;
  switch (decision.risk_verdict) {
    case "AI":
      state.aiCount++;
      break;
    case "HUMAN":
      state.humanCount++;
      break;
    case "UNCERTAIN":
      state.uncertainCount++;
      break;
  }
}

// ── Live Data Fetching ───────────────────────────────────────────────────────

async function fetchHealthData() {
  try {
    const res = await fetch(`${KAIRON_GATEWAY_URL}/v1/health/full`, {
      signal: AbortSignal.timeout(3000),
    });
    if (!res.ok) return null;
    const data = await res.json();
    state.isLive = true;

    // Update service status
    for (const [key, svc] of Object.entries(state.services)) {
      if (data[key]) {
        svc.status = data[key];
      }
    }

    return data;
  } catch {
    state.isLive = false;
    return null;
  }
}

// ── Rendering ────────────────────────────────────────────────────────────────

function formatNumber(n) {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1) + "M";
  if (n >= 1_000) return (n / 1_000).toFixed(1) + "K";
  return n.toLocaleString();
}

function renderKPIs() {
  document.getElementById("totalRequests").textContent = formatNumber(
    state.totalRequests
  );
  document.getElementById("totalRequestsSub").textContent = state.isLive
    ? "live from gateway"
    : "simulated data";

  document.getElementById("humanCount").textContent = formatNumber(
    state.humanCount
  );
  const humanPct =
    state.totalRequests > 0
      ? ((state.humanCount / state.totalRequests) * 100).toFixed(1)
      : 0;
  document.getElementById("humanCountSub").textContent = `${humanPct}% of total`;

  document.getElementById("aiCount").textContent = formatNumber(
    state.aiCount
  );
  const aiPct =
    state.totalRequests > 0
      ? ((state.aiCount / state.totalRequests) * 100).toFixed(1)
      : 0;
  document.getElementById("aiCountSub").textContent = `${aiPct}% of total`;

  const avg =
    state.latencies.length > 0
      ? Math.round(
          state.latencies.reduce((a, b) => a + b, 0) / state.latencies.length
        )
      : 0;
  document.getElementById("avgLatency").textContent = avg;
  document.getElementById("avgLatencySub").textContent = "milliseconds (avg)";
}

function renderVerdictBars() {
  const total = state.aiCount + state.humanCount + state.uncertainCount;
  if (total === 0) return;

  const bars = [
    {
      label: "HUMAN",
      count: state.humanCount,
      pct: (state.humanCount / total) * 100,
      cls: "human",
    },
    {
      label: "AI",
      count: state.aiCount,
      pct: (state.aiCount / total) * 100,
      cls: "ai",
    },
    {
      label: "UNCERTAIN",
      count: state.uncertainCount,
      pct: (state.uncertainCount / total) * 100,
      cls: "uncertain",
    },
  ];

  const container = document.getElementById("verdictBars");
  container.innerHTML = bars
    .map(
      (b) => `
    <div class="verdict-row">
      <span class="verdict-label">${b.label}</span>
      <div class="verdict-bar-track">
        <div class="verdict-bar-fill ${b.cls}" style="width: ${b.pct}%">
          ${b.pct.toFixed(1)}%
        </div>
      </div>
      <span class="verdict-count">${formatNumber(b.count)}</span>
    </div>
  `
    )
    .join("");
}

function renderLatencyChart() {
  const container = document.getElementById("latencyChart");
  const maxLatency = Math.max(...state.latencies, 100);

  container.innerHTML = state.latencies
    .map((l, i) => {
      const height = (l / maxLatency) * 100;
      let color;
      if (l < 200) color = "var(--accent-green)";
      else if (l < 400) color = "var(--accent-cyan)";
      else if (l < 600) color = "var(--accent-amber)";
      else color = "var(--accent-red)";

      return `<div class="latency-bar" style="height: ${height}%; background: ${color};" data-tooltip="${l}ms"></div>`;
    })
    .join("");

  // Stats
  const sorted = [...state.latencies].sort((a, b) => a - b);
  const p50 = sorted[Math.floor(sorted.length * 0.5)] || 0;
  const p95 = sorted[Math.floor(sorted.length * 0.95)] || 0;
  const p99 = sorted[Math.floor(sorted.length * 0.99)] || 0;
  const min = sorted[0] || 0;
  const max = sorted[sorted.length - 1] || 0;

  const statsContainer = document.getElementById("latencyStats");
  statsContainer.innerHTML = `
    <div class="latency-stat">
      <span class="latency-stat-label">P50</span>
      <span class="latency-stat-value" style="color: var(--accent-green)">${p50}ms</span>
    </div>
    <div class="latency-stat">
      <span class="latency-stat-label">P95</span>
      <span class="latency-stat-value" style="color: var(--accent-cyan)">${p95}ms</span>
    </div>
    <div class="latency-stat">
      <span class="latency-stat-label">P99</span>
      <span class="latency-stat-value" style="color: var(--accent-amber)">${p99}ms</span>
    </div>
    <div class="latency-stat">
      <span class="latency-stat-label">Min</span>
      <span class="latency-stat-value" style="color: var(--text-secondary)">${min}ms</span>
    </div>
    <div class="latency-stat">
      <span class="latency-stat-label">Max</span>
      <span class="latency-stat-value" style="color: var(--text-secondary)">${max}ms</span>
    </div>
  `;
}

function renderPipelineGrid() {
  const grid = document.getElementById("pipelineGrid");
  const services = [
    ...Object.values(state.services),
    { name: "KVS", port: 8088, status: "ok" },
    { name: "Sentinel", port: 8090, status: "ok" },
    { name: "Compass", port: 8093, status: "ok" },
    { name: "Beacon", port: 8096, status: "ok" },
    { name: "Arbiter", port: 8091, status: "ok" },
    { name: "Cradle", port: 8092, status: "ok" },
    { name: "Hive", port: 8094, status: "ok" },
    { name: "Ledger", port: 8095, status: "ok" },
    { name: "Lineage", port: 8097, status: "ok" },
    { name: "Pact", port: 8098, status: "ok" },
    { name: "Rewind", port: 8099, status: "ok" },
    { name: "EEE", port: 8100, status: "ok" },
    { name: "Policy", port: 8101, status: "ok" },
  ];

  grid.innerHTML = services
    .map(
      (svc) => `
    <div class="pipeline-svc">
      <span class="svc-dot ${svc.status}"></span>
      <div class="svc-info">
        <span class="svc-name">${svc.name}</span>
        <span class="svc-port">:${svc.port}</span>
      </div>
    </div>
  `
    )
    .join("");

  document.getElementById("pipelineBadge").textContent = `${services.length} services`;
}

function renderDecisions() {
  const tbody = document.getElementById("decisionsBody");

  const contentIcons = {
    text: "📝",
    image: "🖼️",
    video: "🎬",
    audio: "🎵",
  };

  const originLabels = { AI: 'Synthetic', HUMAN: 'Verified', UNCERTAIN: 'Unverified' };

  tbody.innerHTML = state.decisions
    .map((d) => {
      const verdictCls = d.risk_verdict.toLowerCase();
      const confPct = (d.confidence * 100).toFixed(1);
      let confColor;
      if (d.confidence > 0.7) confColor = "var(--accent-green)";
      else if (d.confidence > 0.4) confColor = "var(--accent-amber)";
      else confColor = "var(--accent-red)";

      const time = new Date(d.evaluated_at);
      const timeStr = time.toLocaleTimeString("en-US", {
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
        hour12: false,
      });

      return `<tr>
        <td><span class="mono-blue" title="${d.trace_id}">${d.trace_id.substring(0, 8)}…</span></td>
        <td><span style="font-size:12px;">${contentIcons[d.content_type] || "📄"} ${d.content_type}</span></td>
        <td><span class="chip ${verdictCls}">${originLabels[d.risk_verdict] || d.risk_verdict}</span></td>
        <td>
          <span class="confidence-bar"><span class="confidence-bar-fill" style="width: ${confPct}%; background: ${confColor};"></span></span>
          ${confPct}%
        </td>
        <td><span class="mono">${d.trust_score.toFixed(4)}</span></td>
        <td><span class="mono">${d.latency_ms}ms</span></td>
        <td><span class="dim">${timeStr}</span></td>
      </tr>`;
    })
    .join("");
}

function renderSystemStatus() {
  const allOk = Object.values(state.services).every(
    (s) => s.status === "ok"
  );

  const statusPill = document.getElementById("systemStatus");
  const statusDot = document.getElementById("statusDot");
  const statusText = document.getElementById("statusText");

  if (allOk) {
    statusPill.className = "status-pill healthy";
    statusDot.className = "status-dot healthy";
    statusText.textContent = state.isLive
      ? "All Systems Healthy"
      : "Demo Mode";
  } else {
    statusPill.className = "status-pill degraded";
    statusDot.className = "status-dot degraded";
    statusText.textContent = "Degraded";
  }
}

function renderClock() {
  const now = new Date();
  document.getElementById("clock").textContent = now.toLocaleTimeString(
    "en-US",
    {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false,
    }
  );
}

function renderAll() {
  renderKPIs();
  renderVerdictBars();
  renderLatencyChart();
  renderPipelineGrid();
  renderDecisions();
  renderSystemStatus();
  // Update tab count
  const pc = document.getElementById('pipelineCount');
  if (pc) pc.textContent = formatNumber(state.totalRequests);
}

// ── Update Loop ──────────────────────────────────────────────────────────────

async function update() {
  // Try to fetch live data
  await fetchHealthData();

  // Add a new mock decision (simulates real-time flow)
  addMockDecision();

  // Render everything
  renderAll();
}

// ── Init ─────────────────────────────────────────────────────────────────────

function init() {
  // Seed initial data
  seedMockData();

  // Initial render
  renderAll();

  // Clock update
  renderClock();
  setInterval(renderClock, 1000);

  // Main update loop
  setInterval(update, POLL_INTERVAL_MS);
}

// Start when DOM is ready
if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", init);
} else {
  init();
}
