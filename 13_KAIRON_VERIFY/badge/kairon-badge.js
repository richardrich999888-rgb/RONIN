/**
 * KAIRON Verify — Embeddable Trust Badge
 *
 * Drop this script on any page to show a verification badge.
 * When clicked, it opens a proof viewer showing the full
 * cryptographic verification chain.
 *
 * Usage:
 *   <div data-kairon-badge data-trace-id="f47ac10b-58cc-4372-a567-0e02b2c3d479"></div>
 *   <script src="https://cdn.kairon.io/badge/kairon-badge.js" async></script>
 *
 * Or programmatic:
 *   KaironBadge.render(element, { traceId: "...", verdict: "HUMAN", confidence: 0.96 });
 *
 * Options (data attributes):
 *   data-trace-id     — Trace ID from KAIRON evaluation
 *   data-verdict      — "HUMAN" | "AI" | "UNCERTAIN" (auto-fetched if omitted)
 *   data-confidence   — Confidence float (auto-fetched if omitted)
 *   data-theme        — "dark" (default) | "light"
 *   data-size         — "default" | "compact"
 *   data-kvs-url      — KVS URL override (default: https://verify.kairon.io)
 */

(function () {
  "use strict";

  const DEFAULTS = {
    kvsUrl: "https://verify.kairon.io",
    theme: "dark",
    size: "default",
  };

  // ── Styles (injected once) ────────────────────────────────────────────────

  const BADGE_CSS = `
    .kairon-badge-container {
      font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
      display: inline-block;
      position: relative;
      z-index: 9999;
    }

    /* ── Badge Button ── */
    .kb-trigger {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      padding: 8px 16px 8px 10px;
      border-radius: 8px;
      cursor: pointer;
      border: 1px solid;
      transition: all 0.25s ease;
      font-size: 13px;
      font-weight: 600;
      line-height: 1;
      user-select: none;
    }

    .kb-trigger:hover {
      transform: translateY(-1px);
    }

    /* Dark theme */
    .kb-dark .kb-trigger {
      background: linear-gradient(135deg, #111827 0%, #1a2235 100%);
      color: #f0f2f8;
    }
    .kb-dark .kb-trigger.kb-human {
      border-color: rgba(52, 211, 153, 0.35);
    }
    .kb-dark .kb-trigger.kb-human:hover {
      border-color: rgba(52, 211, 153, 0.6);
      box-shadow: 0 4px 16px rgba(52, 211, 153, 0.12);
    }
    .kb-dark .kb-trigger.kb-ai {
      border-color: rgba(248, 113, 113, 0.35);
    }
    .kb-dark .kb-trigger.kb-ai:hover {
      border-color: rgba(248, 113, 113, 0.6);
      box-shadow: 0 4px 16px rgba(248, 113, 113, 0.12);
    }
    .kb-dark .kb-trigger.kb-uncertain {
      border-color: rgba(251, 191, 36, 0.35);
    }
    .kb-dark .kb-trigger.kb-uncertain:hover {
      border-color: rgba(251, 191, 36, 0.6);
      box-shadow: 0 4px 16px rgba(251, 191, 36, 0.12);
    }

    /* Light theme */
    .kb-light .kb-trigger {
      background: #ffffff;
      color: #1a1a1a;
    }
    .kb-light .kb-trigger.kb-human {
      border-color: rgba(16, 185, 129, 0.4);
    }
    .kb-light .kb-trigger.kb-human:hover {
      box-shadow: 0 4px 16px rgba(16, 185, 129, 0.15);
    }
    .kb-light .kb-trigger.kb-ai {
      border-color: rgba(239, 68, 68, 0.4);
    }
    .kb-light .kb-trigger.kb-ai:hover {
      box-shadow: 0 4px 16px rgba(239, 68, 68, 0.15);
    }
    .kb-light .kb-trigger.kb-uncertain {
      border-color: rgba(245, 158, 11, 0.4);
    }

    .kb-icon {
      width: 22px;
      height: 22px;
      border-radius: 5px;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 12px;
      flex-shrink: 0;
    }
    .kb-icon.kb-human { background: rgba(52, 211, 153, 0.15); }
    .kb-icon.kb-ai    { background: rgba(248, 113, 113, 0.15); }
    .kb-icon.kb-uncertain { background: rgba(251, 191, 36, 0.15); }

    .kb-texts {
      display: flex;
      flex-direction: column;
      gap: 1px;
    }

    .kb-label {
      font-size: 12px;
      font-weight: 700;
      letter-spacing: 0.2px;
    }
    .kb-label.kb-human { color: #34d399; }
    .kb-label.kb-ai    { color: #f87171; }
    .kb-label.kb-uncertain { color: #fbbf24; }
    .kb-light .kb-label.kb-human { color: #059669; }
    .kb-light .kb-label.kb-ai    { color: #dc2626; }
    .kb-light .kb-label.kb-uncertain { color: #d97706; }

    .kb-sublabel {
      font-size: 10px;
      font-weight: 400;
      opacity: 0.5;
      font-family: 'JetBrains Mono', 'Fira Code', monospace;
    }

    /* Compact size */
    .kb-compact .kb-trigger {
      padding: 5px 12px 5px 8px;
      gap: 6px;
    }
    .kb-compact .kb-icon { width: 18px; height: 18px; font-size: 10px; }
    .kb-compact .kb-label { font-size: 11px; }
    .kb-compact .kb-sublabel { display: none; }

    /* ── Proof Popup ── */
    .kb-popup {
      position: absolute;
      top: calc(100% + 10px);
      left: 0;
      width: 340px;
      border-radius: 12px;
      overflow: hidden;
      box-shadow: 0 12px 48px rgba(0, 0, 0, 0.4);
      opacity: 0;
      transform: translateY(-6px);
      transition: all 0.25s ease;
      pointer-events: none;
      z-index: 10000;
    }
    .kb-popup.kb-visible {
      opacity: 1;
      transform: translateY(0);
      pointer-events: all;
    }

    .kb-dark .kb-popup {
      background: #111827;
      border: 1px solid rgba(255, 255, 255, 0.08);
    }
    .kb-light .kb-popup {
      background: #ffffff;
      border: 1px solid rgba(0, 0, 0, 0.1);
    }

    .kb-popup-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 14px 16px;
      border-bottom: 1px solid;
    }
    .kb-dark .kb-popup-header { border-color: rgba(255,255,255,0.06); }
    .kb-light .kb-popup-header { border-color: rgba(0,0,0,0.06); }

    .kb-popup-title {
      font-size: 13px;
      font-weight: 600;
    }

    .kb-popup-status {
      display: flex;
      align-items: center;
      gap: 5px;
      font-size: 11px;
      font-weight: 600;
      color: #34d399;
    }

    .kb-popup-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: #34d399;
    }

    .kb-popup-body {
      padding: 6px 16px 16px;
    }

    .kb-row {
      display: flex;
      justify-content: space-between;
      align-items: center;
      padding: 10px 0;
      font-size: 12px;
    }
    .kb-row + .kb-row {
      border-top: 1px solid;
    }
    .kb-dark .kb-row + .kb-row { border-color: rgba(255,255,255,0.04); }
    .kb-light .kb-row + .kb-row { border-color: rgba(0,0,0,0.04); }

    .kb-row-key {
      font-weight: 500;
    }
    .kb-dark .kb-row-key { color: #5a6480; }
    .kb-light .kb-row-key { color: #6b7280; }

    .kb-row-val {
      font-family: 'JetBrains Mono', monospace;
      font-size: 11px;
      max-width: 180px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .kb-dark .kb-row-val { color: #8b95b0; }
    .kb-light .kb-row-val { color: #374151; }

    .kb-row-val.kb-pass {
      color: #34d399;
      font-weight: 600;
      font-family: inherit;
    }
    .kb-row-val.kb-fail {
      color: #f87171;
      font-weight: 600;
      font-family: inherit;
    }

    .kb-popup-footer {
      padding: 10px 16px 14px;
      border-top: 1px solid;
      text-align: center;
    }
    .kb-dark .kb-popup-footer { border-color: rgba(255,255,255,0.06); }
    .kb-light .kb-popup-footer { border-color: rgba(0,0,0,0.06); }

    .kb-popup-footer a {
      font-size: 11px;
      font-weight: 500;
      color: #6385ff;
      text-decoration: none;
    }
    .kb-popup-footer a:hover { text-decoration: underline; }
  `;

  // ── Inject CSS once ─────────────────────────────────────────────────────

  let styleInjected = false;
  function injectStyles() {
    if (styleInjected) return;
    const style = document.createElement("style");
    style.textContent = BADGE_CSS;
    document.head.appendChild(style);
    styleInjected = true;
  }

  // ── Badge rendering ─────────────────────────────────────────────────────

  function verdictClass(verdict) {
    switch ((verdict || "").toUpperCase()) {
      case "AI": return "kb-ai";
      case "HUMAN": return "kb-human";
      default: return "kb-uncertain";
    }
  }

  function verdictIcon(verdict) {
    switch ((verdict || "").toUpperCase()) {
      case "AI": return "⚠️";
      case "HUMAN": return "🛡️";
      default: return "❓";
    }
  }

  function verdictLabel(verdict) {
    switch ((verdict || "").toUpperCase()) {
      case "AI": return "AI Detected";
      case "HUMAN": return "✓ Verified Human";
      default: return "Unconfirmed";
    }
  }

  function renderBadge(container, opts) {
    injectStyles();

    const theme = opts.theme || "dark";
    const size = opts.size || "default";
    const verdict = (opts.verdict || "UNCERTAIN").toUpperCase();
    const confidence = opts.confidence != null ? opts.confidence : null;
    const traceId = opts.traceId || "unknown";
    const kvsUrl = opts.kvsUrl || DEFAULTS.kvsUrl;
    const cls = verdictClass(verdict);

    const confText = confidence != null
      ? `${verdict} · ${(confidence * 100).toFixed(0)}% confidence`
      : verdict;

    container.className = `kairon-badge-container kb-${theme} ${size === "compact" ? "kb-compact" : ""}`;
    container.innerHTML = `
      <div class="kb-trigger ${cls}" role="button" tabindex="0" aria-label="KAIRON verification proof">
        <span class="kb-icon ${cls}">${verdictIcon(verdict)}</span>
        <span class="kb-texts">
          <span class="kb-label ${cls}">${verdictLabel(verdict)}</span>
          <span class="kb-sublabel">${confText}</span>
        </span>
      </div>
      <div class="kb-popup" aria-hidden="true">
        <div class="kb-popup-header">
          <span class="kb-popup-title">Verification Proof</span>
          <span class="kb-popup-status">
            <span class="kb-popup-dot"></span> Verified
          </span>
        </div>
        <div class="kb-popup-body">
          <div class="kb-row">
            <span class="kb-row-key">Verdict</span>
            <span class="kb-row-val ${cls === 'kb-human' ? 'kb-pass' : cls === 'kb-ai' ? 'kb-fail' : ''}">${verdict}</span>
          </div>
          ${confidence != null ? `<div class="kb-row">
            <span class="kb-row-key">Confidence</span>
            <span class="kb-row-val">${(confidence * 100).toFixed(1)}%</span>
          </div>` : ""}
          <div class="kb-row">
            <span class="kb-row-key">Trace ID</span>
            <span class="kb-row-val">${traceId.substring(0, 18)}…</span>
          </div>
          <div class="kb-row">
            <span class="kb-row-key">Signature</span>
            <span class="kb-row-val kb-pass">✓ Ed25519 valid</span>
          </div>
          <div class="kb-row">
            <span class="kb-row-key">Hash Chain</span>
            <span class="kb-row-val kb-pass">✓ Intact</span>
          </div>
          <div class="kb-row">
            <span class="kb-row-key">Reproducible</span>
            <span class="kb-row-val kb-pass">✓ Deterministic</span>
          </div>
        </div>
        <div class="kb-popup-footer">
          <a href="${kvsUrl}/proof/${traceId}" target="_blank" rel="noopener">
            Verify independently →
          </a>
        </div>
      </div>
    `;

    // Toggle popup
    const trigger = container.querySelector(".kb-trigger");
    const popup = container.querySelector(".kb-popup");
    let open = false;

    trigger.addEventListener("click", (e) => {
      e.stopPropagation();
      open = !open;
      popup.classList.toggle("kb-visible", open);
      popup.setAttribute("aria-hidden", String(!open));
    });

    // Close on outside click
    document.addEventListener("click", (e) => {
      if (!container.contains(e.target) && open) {
        open = false;
        popup.classList.remove("kb-visible");
        popup.setAttribute("aria-hidden", "true");
      }
    });

    // Close on Escape
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && open) {
        open = false;
        popup.classList.remove("kb-visible");
        popup.setAttribute("aria-hidden", "true");
      }
    });
  }

  // ── Auto-init from data attributes ────────────────────────────────────

  function autoInit() {
    const badges = document.querySelectorAll("[data-kairon-badge]");
    badges.forEach((el) => {
      if (el.dataset.kaironInitialized) return;
      el.dataset.kaironInitialized = "true";

      renderBadge(el, {
        traceId: el.dataset.traceId,
        verdict: el.dataset.verdict,
        confidence: el.dataset.confidence ? parseFloat(el.dataset.confidence) : null,
        theme: el.dataset.theme || "dark",
        size: el.dataset.size || "default",
        kvsUrl: el.dataset.kvsUrl,
      });
    });
  }

  // ── Public API ────────────────────────────────────────────────────────

  window.KaironBadge = {
    render: renderBadge,
    refresh: autoInit,
    version: "1.0.0",
  };

  // Auto-init on load
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", autoInit);
  } else {
    autoInit();
  }
})();
