/**
 * KAIRON Verify — Chrome Extension Background Service Worker
 *
 * Handles:
 *   - Context menu "Verify this content" action
 *   - Communication between popup and content script
 *   - API calls to KAIRON Gateway
 */

// ── Context Menu ─────────────────────────────────────────────────────────────

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "kairon-verify-selection",
    title: "🛡️ Verify with KAIRON",
    contexts: ["selection"],
  });

  chrome.contextMenus.create({
    id: "kairon-verify-page",
    title: "🛡️ Verify this page",
    contexts: ["page"],
  });
});

// ── Context Menu Click Handler ───────────────────────────────────────────────

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const config = await getConfig();

  if (info.menuItemId === "kairon-verify-selection" && info.selectionText) {
    const result = await verifyContent(
      info.selectionText,
      "text",
      config
    );
    // Send result to content script for display
    chrome.tabs.sendMessage(tab.id, {
      type: "KAIRON_VERIFY_RESULT",
      result,
      selectedText: info.selectionText.substring(0, 100),
    });
  }

  if (info.menuItemId === "kairon-verify-page") {
    // Get page text from content script
    chrome.tabs.sendMessage(
      tab.id,
      { type: "KAIRON_GET_PAGE_TEXT" },
      async (response) => {
        if (response && response.text) {
          const result = await verifyContent(
            response.text,
            "text",
            config
          );
          chrome.tabs.sendMessage(tab.id, {
            type: "KAIRON_VERIFY_RESULT",
            result,
            selectedText: "Full page content",
          });
        }
      }
    );
  }
});

// ── Message Handler (from popup) ─────────────────────────────────────────────

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg.type === "KAIRON_VERIFY") {
    (async () => {
      const config = await getConfig();
      const result = await verifyContent(msg.content, msg.contentType, config);
      sendResponse(result);
    })();
    return true; // async response
  }

  if (msg.type === "KAIRON_SAVE_CONFIG") {
    chrome.storage.local.set({ kaironConfig: msg.config });
    sendResponse({ ok: true });
    return false;
  }

  if (msg.type === "KAIRON_GET_CONFIG") {
    (async () => {
      const config = await getConfig();
      sendResponse(config);
    })();
    return true;
  }
});

// ── Config ───────────────────────────────────────────────────────────────────

async function getConfig() {
  return new Promise((resolve) => {
    chrome.storage.local.get("kaironConfig", (data) => {
      resolve(
        data.kaironConfig || {
          gatewayUrl: "http://localhost:8080",
          apiKey: "kairon-dev-key",
        }
      );
    });
  });
}

// ── API Call ──────────────────────────────────────────────────────────────────

async function verifyContent(content, contentType, config) {
  const startTime = Date.now();

  try {
    const formData = new FormData();
    formData.append("content", new Blob([content]), "content");
    formData.append("content_type", contentType);
    formData.append("agent_token", "chrome-extension-v1");

    const response = await fetch(`${config.gatewayUrl}/v1/trust/evaluate`, {
      method: "POST",
      headers: { "X-API-Key": config.apiKey },
      body: formData,
      signal: AbortSignal.timeout(30000),
    });

    if (!response.ok) {
      const error = await response.text();
      return {
        ok: false,
        error: `HTTP ${response.status}: ${error}`,
        latencyMs: Date.now() - startTime,
      };
    }

    const data = await response.json();
    return {
      ok: true,
      verdict: data.risk_verdict || "UNCERTAIN",
      confidence: data.confidence || 0,
      trustScore: data.trust_score || 0.5,
      traceId: data.trace_id,
      riskLevel: data.risk_level || "UNKNOWN",
      decisionBasis: data.decision_basis || [],
      latencyMs: data.latency_ms || Date.now() - startTime,
      kts: data.kts || null,
    };
  } catch (err) {
    return {
      ok: false,
      error: err.message || "Network error",
      latencyMs: Date.now() - startTime,
    };
  }
}
