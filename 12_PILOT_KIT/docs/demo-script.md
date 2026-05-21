# KAIRON — 5-Minute CTO Demo Script

> **Audience:** CTO / CISO of a regulated enterprise (banking, insurance, healthcare)
> **Goal:** Secure a 90-day pilot commitment
> **Setup:** Open `dashboard/index.html` in Chrome. Full screen. Dark mode.

---

## Opening (30 seconds)

> *"Let me show you what happens when your AI agents are actually auditable."*

**Do NOT start with architecture slides.** Start with the dashboard. The product sells itself.

---

## Act 1: The Control Plane (60 seconds)

### Show: Trust Pipeline Tab

> *"This is your real-time view across the entire KAIRON stack. Right now you're seeing [X] evaluations processed — content verified as human-origin, AI-synthetic, or uncertain. Every decision is logged."*

**Point out:**
- ⚡ Live counter incrementing (top-left KPI)
- 📊 Origin distribution — green/red/amber bars
- 📉 Latency chart — sub-500ms per evaluation
- 🔧 22 services running in the pipeline grid

> *"This runs on your infrastructure. No data leaves your network."*

---

## Act 2: Agent Governance (90 seconds)

### Click → Agent Governance Tab

> *"Here's where it gets interesting. This is Sentinel — our policy enforcement engine."*

**Point out:**
- 🛡️ **Sentinel verdicts** — "70% of agent actions are allowed. 10% are blocked by policy. These aren't heuristics — it's a deterministic bytecode VM. The same input always produces the same verdict."
- 📈 **Compass drift chart** — "This is behavioral drift detection. We're running CUSUM statistics on every agent. If an agent starts doing things it normally doesn't do, we catch it before it causes damage."
- 🚨 **Beacon alerts** — "Two critical alerts in the last hour. One was a PII access attempt — automatically blocked. The other was a drift threshold breach — agent was suspended automatically."

> *"Your agents have a kill switch. If anything goes wrong, Sentinel blocks and Beacon alerts you. Instantly."*

### Pause for reaction.

The CTO will usually ask: "How do we define the policies?" 

> *"Policies are bytecode programs — you write rules, we compile them. Rate limits, PII guards, human-in-the-loop gates for high-value actions. They execute in bounded cycles — impossible to hang or loop forever."*

---

## Act 3: The Audit Chain (60 seconds)

### Click → Audit Explorer Tab

> *"This is Chrono — the audit chain. Every action your agents take is recorded in a SHA3-256 hash chain. Each entry links to the previous one. If anyone tampers with a single entry, the chain breaks and we detect it."*

**Point out:**
- ✅ Green banner: "Chain integrity verified — [N] entries, no breaks detected"
- 🔐 **NM-A4 delegated entries** — "See these purple tags? Those are delegation bindings. They cryptographically prove which human authorized that agent action. When your regulator asks 'who approved this?', you have a mathematical proof."
- 🔗 Click on an entry to expand — show the full hash, previous hash, canonical format

> *"This isn't a log file. It's a cryptographic proof. You can hand this to your auditor and they can independently verify every entry."*

---

## Act 4: The Compliance Report (60 seconds)

### Click → Compliance Tab

> *"93% compliance with EU AI Act Article 50, effective August next year. And your RBI/SEBI requirements."*

**Point out the checklists:**
- ✓ marks on each item
- ◐ partial marks (Art. 9 risk register, data localization)
- "The two gaps are operational, not technical — we tell you exactly what to do."

### Click "Generate Compliance Report"

> *"One click. This is what your auditor sees."*

**The report opens in a new tab.** Scroll through:
- Cover page with compliance score
- Agent registry showing all governed agents
- Policy rule table with invocation counts
- Chain integrity proof with hash diagram
- Delegation log showing human authorization
- Regulatory checklist with evidence mapping

> *"This is the difference between spending six weeks preparing for an audit and clicking a button."*

---

## Act 5: The Integration (30 seconds)

> *"Integration is three lines of code."*

Show the README or have it on a slide:

```javascript
import { KaironLangChainCallback } from '@kairon/agent/langchain';
const agent = new AgentExecutor({
  callbacks: [new KaironLangChainCallback({ apiKey: 'ktn_...' })]
});
// Done. Every tool call is now governed.
```

> *"Your developers add three lines. Your agents are now policy-enforced, drift-monitored, and hash-chain audited. No architectural changes. No new training."*

---

## Close (30 seconds)

> *"You have [X] agents in production or planning to deploy. Right now, none of them are auditable. The EU AI Act takes effect in 16 months. Your regulator is going to ask you one question: 'Can you prove what your AI did?'"*

> *"KAIRON gives you the answer."*

> *"We're offering a 90-day pilot — we deploy on your infrastructure, integrate with your agents, and within the first week you'll have a dashboard like this showing your actual agent fleet. By day 30, you'll have your first compliance report."*

> *"Shall we scope the pilot?"*

---

## Objection Handling

### "We can build this ourselves"

> *"You can build logging. You can't build a deterministic policy VM, CUSUM drift detection, and a SHA3-256 hash chain with delegation binding in a timeline that matters. We have 4 patents pending on the core mechanisms. This is 18 months of R&D you'd need to replicate, and the regulation deadline doesn't move."*

### "How does this compare to Guardrails AI?"

> *"Guardrails is input/output filtering — it checks what goes into and comes out of an LLM. We're governance infrastructure — we control what agents DO, prove what they DID, and document who AUTHORIZED it. They're complementary. We often run alongside them."*

### "What about vendor lock-in?"

> *"Self-hosted. Your data never touches our servers. The SDK is open-source. The audit chain format is an open standard (KTN v1.0). If you stop using KAIRON tomorrow, your audit data is still independently verifiable."*

### "What's the performance impact?"

> *"Policy checks add 2-5ms per agent action. Audit logging is asynchronous — zero latency impact. The entire pipeline runs sub-500ms including content evaluation."*

### "We're not using LangChain"

> *"The core SDK works with any JavaScript or Python agent. LangChain and CrewAI are just convenience wrappers. If you're using a custom framework, integration is still 5-10 lines — checkPolicy before, logAction after."*

---

## Demo Checklist

Before the demo, verify:

- [ ] Dashboard loads at `dashboard/index.html`
- [ ] All 4 tabs render correctly (Trust Pipeline, Governance, Audit, Compliance)
- [ ] Simulation data is populating (counters incrementing)
- [ ] "Generate Report" button opens `compliance-report.html`
- [ ] Report renders all 9 sections
- [ ] Print/Save PDF works
- [ ] Full screen, dark mode, no other tabs visible
- [ ] Browser developer tools closed
- [ ] Laptop plugged in (no battery warnings)
- [ ] Backup: screenshots saved in case of WiFi issues

---

*Total demo time: ~5 minutes. Leave 10 minutes for questions. Close with pilot scoping.*
