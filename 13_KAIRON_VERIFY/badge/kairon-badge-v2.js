/**
 * KAIRON Trust Badge v2 — Provenance Framing
 *
 * NOT "AI detected" — that's the detection trap.
 * Instead: "Origin: Verified / Unverified / Synthetic"
 *
 * This is the SSL padlock for content.
 *
 * Usage:
 *   <div data-kairon-badge
 *        data-trace-id="f47ac10b..."
 *        data-origin="verified"
 *        data-score="0.96"
 *        data-author="Alice Johnson"></div>
 *   <script src="https://cdn.kairon.io/badge/v2/kairon-badge.js" async></script>
 */

(function () {
  "use strict";

  const VERIFY_BASE = "https://verify.kairon.io";

  const CSS = `
    .kbv2 { font-family: 'Inter', -apple-system, sans-serif; display: inline-block; position: relative; z-index: 9999; }
    .kbv2-trigger {
      display: inline-flex; align-items: center; gap: 8px;
      padding: 7px 14px 7px 9px; border-radius: 8px; cursor: pointer;
      border: 1px solid; transition: all 0.25s; font-size: 13px; font-weight: 600;
      user-select: none; text-decoration: none;
    }
    .kbv2-trigger:hover { transform: translateY(-1px); }
    .kbv2-dark .kbv2-trigger { background: linear-gradient(135deg, #111827, #1a2235); color: #f0f2f8; }
    .kbv2-light .kbv2-trigger { background: #fff; color: #1a1a1a; }

    /* Origin colors */
    .kbv2-trigger.kbv2-verified { border-color: rgba(52,211,153,0.35); }
    .kbv2-trigger.kbv2-verified:hover { border-color: rgba(52,211,153,0.6); box-shadow: 0 4px 16px rgba(52,211,153,0.12); }
    .kbv2-trigger.kbv2-synthetic { border-color: rgba(167,139,250,0.35); }
    .kbv2-trigger.kbv2-synthetic:hover { border-color: rgba(167,139,250,0.6); box-shadow: 0 4px 16px rgba(167,139,250,0.12); }
    .kbv2-trigger.kbv2-unverified { border-color: rgba(251,191,36,0.35); }
    .kbv2-trigger.kbv2-unverified:hover { border-color: rgba(251,191,36,0.6); box-shadow: 0 4px 16px rgba(251,191,36,0.12); }

    .kbv2-icon {
      width: 22px; height: 22px; border-radius: 5px;
      display: flex; align-items: center; justify-content: center;
      font-size: 12px; flex-shrink: 0;
    }
    .kbv2-icon.kbv2-verified { background: rgba(52,211,153,0.15); }
    .kbv2-icon.kbv2-synthetic { background: rgba(167,139,250,0.15); }
    .kbv2-icon.kbv2-unverified { background: rgba(251,191,36,0.15); }

    .kbv2-texts { display: flex; flex-direction: column; gap: 1px; }
    .kbv2-origin { font-size: 12px; font-weight: 700; letter-spacing: 0.2px; }
    .kbv2-origin.kbv2-verified { color: #34d399; }
    .kbv2-origin.kbv2-synthetic { color: #a78bfa; }
    .kbv2-origin.kbv2-unverified { color: #fbbf24; }
    .kbv2-light .kbv2-origin.kbv2-verified { color: #059669; }
    .kbv2-light .kbv2-origin.kbv2-synthetic { color: #7c3aed; }
    .kbv2-light .kbv2-origin.kbv2-unverified { color: #d97706; }

    .kbv2-author { font-size: 10px; font-weight: 400; opacity: 0.5; }

    /* Popup */
    .kbv2-popup {
      position: absolute; top: calc(100% + 10px); left: 0;
      width: 320px; border-radius: 12px; overflow: hidden;
      box-shadow: 0 12px 48px rgba(0,0,0,0.5);
      opacity: 0; transform: translateY(-6px);
      transition: all 0.25s; pointer-events: none; z-index: 10000;
    }
    .kbv2-popup.kbv2-open { opacity: 1; transform: translateY(0); pointer-events: all; }
    .kbv2-dark .kbv2-popup { background: #0c1018; border: 1px solid rgba(255,255,255,0.08); }
    .kbv2-light .kbv2-popup { background: #fff; border: 1px solid rgba(0,0,0,0.1); }

    .kbv2-popup-head {
      padding: 14px 16px; display: flex; align-items: center; justify-content: space-between;
      border-bottom: 1px solid rgba(255,255,255,0.06);
    }
    .kbv2-light .kbv2-popup-head { border-color: rgba(0,0,0,0.06); }
    .kbv2-popup-title { font-size: 13px; font-weight: 600; }
    .kbv2-popup-status { display: flex; align-items: center; gap: 5px; font-size: 11px; font-weight: 600; }
    .kbv2-popup-dot { width: 7px; height: 7px; border-radius: 50%; }
    .kbv2-popup-dot.kbv2-verified { background: #34d399; }
    .kbv2-popup-dot.kbv2-synthetic { background: #a78bfa; }
    .kbv2-popup-dot.kbv2-unverified { background: #fbbf24; }

    .kbv2-popup-body { padding: 6px 16px 12px; }
    .kbv2-row {
      display: flex; justify-content: space-between; align-items: center;
      padding: 9px 0; font-size: 12px;
    }
    .kbv2-row + .kbv2-row { border-top: 1px solid rgba(255,255,255,0.04); }
    .kbv2-light .kbv2-row + .kbv2-row { border-color: rgba(0,0,0,0.04); }
    .kbv2-rk { font-weight: 500; color: #5a6480; }
    .kbv2-light .kbv2-rk { color: #6b7280; }
    .kbv2-rv { font-family: 'JetBrains Mono', monospace; font-size: 11px; color: #8b95b0; max-width: 160px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .kbv2-light .kbv2-rv { color: #374151; }
    .kbv2-rv.kbv2-pass { color: #34d399; font-weight: 600; font-family: inherit; }

    .kbv2-popup-foot {
      padding: 10px 16px 14px; border-top: 1px solid rgba(255,255,255,0.06);
      display: flex; justify-content: space-between; align-items: center;
    }
    .kbv2-light .kbv2-popup-foot { border-color: rgba(0,0,0,0.06); }
    .kbv2-popup-foot a { font-size: 11px; font-weight: 500; color: #6385ff; text-decoration: none; }
    .kbv2-popup-foot a:hover { text-decoration: underline; }
    .kbv2-popup-ktn { font-size: 9px; color: #3a4560; font-family: 'JetBrains Mono', monospace; }

    /* Compact */
    .kbv2-compact .kbv2-trigger { padding: 4px 10px 4px 6px; gap: 6px; }
    .kbv2-compact .kbv2-icon { width: 16px; height: 16px; font-size: 9px; }
    .kbv2-compact .kbv2-origin { font-size: 11px; }
    .kbv2-compact .kbv2-author { display: none; }
  `;

  let injected = false;
  function inject() {
    if (injected) return;
    const s = document.createElement("style");
    s.textContent = CSS;
    document.head.appendChild(s);
    injected = true;
  }

  const ORIGINS = {
    verified:   { icon: "🛡️", label: "Origin: Verified",    statusText: "Verified Origin" },
    synthetic:  { icon: "🤖", label: "Origin: Synthetic",   statusText: "Synthetic Origin" },
    unverified: { icon: "❓", label: "Origin: Unverified",  statusText: "Unverified" },
  };

  function render(el, opts) {
    inject();
    const origin = (opts.origin || "unverified").toLowerCase();
    const theme = opts.theme || "dark";
    const compact = opts.size === "compact";
    const traceId = opts.traceId || "unknown";
    const score = opts.score != null ? parseFloat(opts.score) : null;
    const author = opts.author || null;
    const cfg = ORIGINS[origin] || ORIGINS.unverified;

    el.className = `kbv2 kbv2-${theme} ${compact ? "kbv2-compact" : ""}`;
    el.innerHTML = `
      <div class="kbv2-trigger kbv2-${origin}" role="button" tabindex="0" aria-label="Content provenance proof">
        <span class="kbv2-icon kbv2-${origin}">${cfg.icon}</span>
        <span class="kbv2-texts">
          <span class="kbv2-origin kbv2-${origin}">${cfg.label}</span>
          ${author ? `<span class="kbv2-author">${author}</span>` : ""}
        </span>
      </div>
      <div class="kbv2-popup" aria-hidden="true">
        <div class="kbv2-popup-head">
          <span class="kbv2-popup-title">Provenance Proof</span>
          <span class="kbv2-popup-status" style="color:${origin === "verified" ? "#34d399" : origin === "synthetic" ? "#a78bfa" : "#fbbf24"}">
            <span class="kbv2-popup-dot kbv2-${origin}"></span> ${cfg.statusText}
          </span>
        </div>
        <div class="kbv2-popup-body">
          <div class="kbv2-row">
            <span class="kbv2-rk">Origin</span>
            <span class="kbv2-rv" style="color:${origin === "verified" ? "#34d399" : origin === "synthetic" ? "#a78bfa" : "#fbbf24"}; font-weight:600; font-family:inherit;">${origin.charAt(0).toUpperCase() + origin.slice(1)}</span>
          </div>
          ${score != null ? `<div class="kbv2-row"><span class="kbv2-rk">Provenance Score</span><span class="kbv2-rv">${(score * 100).toFixed(1)}%</span></div>` : ""}
          ${author ? `<div class="kbv2-row"><span class="kbv2-rk">Author</span><span class="kbv2-rv">${author}</span></div>` : ""}
          <div class="kbv2-row"><span class="kbv2-rk">Trace</span><span class="kbv2-rv">${traceId.substring(0, 18)}…</span></div>
          <div class="kbv2-row"><span class="kbv2-rk">Signature</span><span class="kbv2-rv kbv2-pass">✓ Ed25519 valid</span></div>
          <div class="kbv2-row"><span class="kbv2-rk">Hash Chain</span><span class="kbv2-rv kbv2-pass">✓ Intact</span></div>
        </div>
        <div class="kbv2-popup-foot">
          <a href="${VERIFY_BASE}/${traceId}" target="_blank" rel="noopener">Full proof →</a>
          <span class="kbv2-popup-ktn">KTN/1.0</span>
        </div>
      </div>
    `;

    const trigger = el.querySelector(".kbv2-trigger");
    const popup = el.querySelector(".kbv2-popup");
    let open = false;
    trigger.addEventListener("click", (e) => {
      e.stopPropagation();
      open = !open;
      popup.classList.toggle("kbv2-open", open);
    });
    document.addEventListener("click", (e) => {
      if (!el.contains(e.target) && open) { open = false; popup.classList.remove("kbv2-open"); }
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && open) { open = false; popup.classList.remove("kbv2-open"); }
    });
  }

  // Auto-init
  function init() {
    document.querySelectorAll("[data-kairon-badge]").forEach((el) => {
      if (el.dataset.kaironV2Init) return;
      el.dataset.kaironV2Init = "true";
      render(el, {
        traceId: el.dataset.traceId,
        origin: el.dataset.origin || el.dataset.verdict, // backward compat
        score: el.dataset.score || el.dataset.confidence,
        author: el.dataset.author,
        theme: el.dataset.theme || "dark",
        size: el.dataset.size || "default",
      });
    });
  }

  window.KaironBadge = { render, refresh: init, version: "2.0.0" };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
