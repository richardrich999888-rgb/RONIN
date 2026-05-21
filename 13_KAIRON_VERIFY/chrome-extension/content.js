/**
 * KAIRON Verify — Chrome Extension Content Script
 *
 * Runs on every page to:
 *   1. Listen for right-click verification requests
 *   2. Display verification results as an overlay
 *   3. Return page text and selected text to background
 */

// ── Message Handler ──────────────────────────────────────────────────────────

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  // Return selected text
  if (msg.type === "KAIRON_GET_SELECTION") {
    const selection = window.getSelection().toString();
    sendResponse({ text: selection });
    return false;
  }

  // Return page body text (for "verify this page")
  if (msg.type === "KAIRON_GET_PAGE_TEXT") {
    const text = document.body.innerText.substring(0, 10000); // Cap at 10K
    sendResponse({ text });
    return false;
  }

  // Display verification result
  if (msg.type === "KAIRON_VERIFY_RESULT") {
    showResultOverlay(msg.result, msg.selectedText);
    return false;
  }
});

// ── Result Overlay ───────────────────────────────────────────────────────────

function showResultOverlay(result, contextText) {
  // Remove existing overlay
  const existing = document.getElementById("kairon-verify-overlay");
  if (existing) existing.remove();

  if (!result || !result.ok) {
    showToast(`KAIRON: ${result ? result.error : "Verification failed"}`, "error");
    return;
  }

  const verdict = (result.verdict || "UNCERTAIN").toUpperCase();
  const conf = ((result.confidence || 0) * 100).toFixed(1);

  let color, icon, label;
  switch (verdict) {
    case "HUMAN":
      color = "#34d399"; icon = "🛡️"; label = "✓ Verified Human";
      break;
    case "AI":
      color = "#f87171"; icon = "⚠️"; label = "AI Detected";
      break;
    default:
      color = "#fbbf24"; icon = "❓"; label = "Uncertain";
  }

  const overlay = document.createElement("div");
  overlay.id = "kairon-verify-overlay";
  overlay.innerHTML = `
    <div class="kvo-card">
      <div class="kvo-header">
        <span class="kvo-logo">
          <span class="kvo-logo-icon">K</span> KAIRON Verify
        </span>
        <button class="kvo-close" onclick="document.getElementById('kairon-verify-overlay').remove()">✕</button>
      </div>
      <div class="kvo-verdict" style="color: ${color}">
        ${icon} ${label}
      </div>
      <div class="kvo-conf">${conf}% confidence · ${result.latencyMs || 0}ms</div>
      <div class="kvo-context">"${(contextText || "").substring(0, 80)}${(contextText || "").length > 80 ? "…" : ""}"</div>
      <div class="kvo-details">
        <div class="kvo-row">
          <span>Trace</span>
          <span class="kvo-mono">${(result.traceId || "—").substring(0, 18)}…</span>
        </div>
        <div class="kvo-row">
          <span>Risk</span>
          <span>${result.riskLevel || "—"}</span>
        </div>
        <div class="kvo-row">
          <span>Proof</span>
          <span style="color: ${result.kts ? "#34d399" : "#5a6480"}">${result.kts ? "✓ Ed25519 signed" : "—"}</span>
        </div>
      </div>
      ${result.decisionBasis && result.decisionBasis.length > 0
        ? `<div class="kvo-reasons">
            ${result.decisionBasis.map((r) => `<div class="kvo-reason">• ${r}</div>`).join("")}
           </div>`
        : ""
      }
    </div>
  `;

  document.body.appendChild(overlay);

  // Auto-dismiss after 15 seconds
  setTimeout(() => {
    const el = document.getElementById("kairon-verify-overlay");
    if (el) {
      el.style.opacity = "0";
      el.style.transform = "translateX(20px)";
      setTimeout(() => el.remove(), 300);
    }
  }, 15000);
}

// ── Toast ────────────────────────────────────────────────────────────────────

function showToast(message, type = "info") {
  const toast = document.createElement("div");
  toast.className = "kairon-toast";
  toast.style.cssText = `
    position: fixed; bottom: 24px; right: 24px; z-index: 999999;
    background: ${type === "error" ? "#1c1017" : "#111827"};
    border: 1px solid ${type === "error" ? "rgba(248,113,113,0.3)" : "rgba(99,133,255,0.3)"};
    color: ${type === "error" ? "#f87171" : "#f0f2f8"};
    padding: 12px 18px; border-radius: 10px;
    font-family: -apple-system, sans-serif; font-size: 13px;
    box-shadow: 0 8px 32px rgba(0,0,0,0.4);
    animation: kairon-slide-in 0.3s ease;
  `;
  toast.textContent = message;
  document.body.appendChild(toast);

  setTimeout(() => {
    toast.style.opacity = "0";
    setTimeout(() => toast.remove(), 300);
  }, 5000);
}
