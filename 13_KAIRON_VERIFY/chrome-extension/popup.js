/**
 * KAIRON Verify — Chrome Extension Popup Logic
 */

const $ = (id) => document.getElementById(id);

// ── Settings toggle ──────────────────────────────────────────────────────────

$("settingsToggle").addEventListener("click", () => {
  const panel = $("settingsPanel");
  panel.classList.toggle("visible");
  if (panel.classList.contains("visible")) {
    loadConfig();
  }
});

$("saveSettings").addEventListener("click", () => {
  const config = {
    gatewayUrl: $("gatewayUrl").value.trim() || "http://localhost:8080",
    apiKey: $("apiKey").value.trim() || "kairon-dev-key",
  };
  chrome.runtime.sendMessage({ type: "KAIRON_SAVE_CONFIG", config });
  $("settingsPanel").classList.remove("visible");
});

function loadConfig() {
  chrome.runtime.sendMessage({ type: "KAIRON_GET_CONFIG" }, (config) => {
    if (config) {
      $("gatewayUrl").value = config.gatewayUrl || "";
      $("apiKey").value = config.apiKey || "";
    }
  });
}

// ── Verify action ────────────────────────────────────────────────────────────

$("verifyBtn").addEventListener("click", async () => {
  const content = $("contentInput").value.trim();
  if (!content) return;

  const btn = $("verifyBtn");
  btn.disabled = true;
  btn.classList.add("loading");
  btn.textContent = "Verifying...";
  $("errorBox").classList.remove("visible");
  $("resultPanel").classList.remove("visible");

  chrome.runtime.sendMessage(
    {
      type: "KAIRON_VERIFY",
      content: content,
      contentType: "text",
    },
    (result) => {
      btn.disabled = false;
      btn.classList.remove("loading");
      btn.textContent = "🛡️ Verify Content";

      if (!result || !result.ok) {
        showError(result ? result.error : "No response from KAIRON");
        return;
      }

      showResult(result);
    }
  );
});

// ── Display result ───────────────────────────────────────────────────────────

function showResult(result) {
  const verdict = (result.verdict || "UNCERTAIN").toUpperCase();
  const conf = result.confidence || 0;

  const verdictLabel = $("verdictLabel");
  verdictLabel.textContent = verdict;
  verdictLabel.className = "verdict-label";

  if (verdict === "HUMAN") {
    verdictLabel.classList.add("human");
    verdictLabel.textContent = "✓ HUMAN";
  } else if (verdict === "AI") {
    verdictLabel.classList.add("ai");
    verdictLabel.textContent = "⚠ AI DETECTED";
  } else {
    verdictLabel.classList.add("uncertain");
    verdictLabel.textContent = "? UNCERTAIN";
  }

  $("verdictConf").textContent = `${(conf * 100).toFixed(1)}% confidence`;
  $("trustScore").textContent = (result.trustScore || 0).toFixed(4);
  $("riskLevel").textContent = result.riskLevel || "—";
  $("latency").textContent = `${result.latencyMs || 0}ms`;

  const traceId = result.traceId || "—";
  $("traceId").textContent = traceId.substring(0, 18) + "…";
  $("traceId").title = traceId;

  const proofEl = $("proofStatus");
  if (result.kts) {
    proofEl.textContent = "✓ KTS v1 signed";
    proofEl.className = "detail-val pass";
  } else {
    proofEl.textContent = "— No proof";
    proofEl.className = "detail-val";
  }

  // Decision basis
  const reasons = result.decisionBasis || [];
  const reasonsList = $("reasonsList");
  if (reasons.length > 0) {
    reasonsList.innerHTML = reasons
      .map((r) => `<div class="reason">${r}</div>`)
      .join("");
    $("reasonsSection").style.display = "block";
  } else {
    $("reasonsSection").style.display = "none";
  }

  $("resultPanel").classList.add("visible");
}

function showError(message) {
  const box = $("errorBox");
  box.textContent = `⚠️ ${message}`;
  box.classList.add("visible");
}

// ── Check for selected text on open ──────────────────────────────────────────

chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
  if (tabs[0]) {
    chrome.tabs.sendMessage(
      tabs[0].id,
      { type: "KAIRON_GET_SELECTION" },
      (response) => {
        if (response && response.text && response.text.trim()) {
          $("contentInput").value = response.text;
        }
      }
    );
  }
});
