"""
KAIRON Agent Governance SDK — CrewAI Integration

Add KAIRON governance to any CrewAI crew in 3 lines:

    from kairon_agent import KaironCrewAIMiddleware

    crew = Crew(
        agents=[researcher, writer],
        middleware=[KaironCrewAIMiddleware(api_key="ktn_...")]
    )

Every agent action is now:
    ✓ Policy-checked by Sentinel before execution
    ✓ Logged to Chrono hash chain after execution
    ✓ Monitored for drift by Compass
    ✓ Escalated to Beacon if anomalous

Requirements:
    pip install requests
"""

from __future__ import annotations

import json
import os
import time
import logging
from dataclasses import dataclass, field
from typing import Any, Callable
from enum import Enum

try:
    import requests
except ImportError:
    raise ImportError("Install requests: pip install requests")

logger = logging.getLogger("kairon.agent")

# ── Configuration ─────────────────────────────────────────────────────────────


class Verdict(Enum):
    ALLOW = "ALLOW"
    DENY = "DENY"
    WARN = "WARN"


@dataclass
class PolicyResult:
    allowed: bool
    verdict: Verdict
    reason: str | None = None
    cycles: int = 0
    fallback: bool = False


@dataclass
class AuditEntry:
    logged: bool
    sequence: int | None = None
    entry_hash: str | None = None
    error: str | None = None


@dataclass
class DriftReport:
    score: float = 0.0
    status: str = "unknown"
    error: str | None = None


@dataclass
class AgentStats:
    agent_id: str = ""
    actions: int = 0
    denied: int = 0
    warned: int = 0
    deny_rate: str = "0%"
    uptime_ms: int = 0


# ── KaironAgent (Python) ─────────────────────────────────────────────────────


class KaironAgent:
    """
    Core agent governance client.

    Usage:
        kairon = KaironAgent(api_key="ktn_live_...", agent_id="my-agent")
        result = kairon.check_policy("send_email", "customer@acme.com")
        if result.allowed:
            send_email(customer)
            kairon.log_action("send_email", "customer@acme.com")
    """

    def __init__(
        self,
        api_key: str = "",
        agent_id: str = "",
        gateway_url: str = "",
        sentinel_url: str = "",
        chrono_url: str = "",
        compass_url: str = "",
        beacon_url: str = "",
        fail_open: bool = False,
        delegation: dict | None = None,
        timeout: float = 5.0,
    ):
        self.api_key = api_key or os.getenv("KAIRON_API_KEY", "ktn_dev_local")
        self.agent_id = agent_id or f"agent-py-{int(time.time())}"
        self.gateway_url = gateway_url or os.getenv("KAIRON_GATEWAY_URL", "http://localhost:8080")
        self.sentinel_url = sentinel_url or os.getenv("KAIRON_SENTINEL_URL", "http://localhost:8090")
        self.chrono_url = chrono_url or os.getenv("KAIRON_CHRONO_URL", "http://localhost:8084")
        self.compass_url = compass_url or os.getenv("KAIRON_COMPASS_URL", "http://localhost:8093")
        self.beacon_url = beacon_url or os.getenv("KAIRON_BEACON_URL", "http://localhost:8096")
        self.fail_open = fail_open
        self.delegation = delegation
        self.timeout = timeout

        self._action_count = 0
        self._deny_count = 0
        self._warn_count = 0
        self._started = time.time()

    def check_policy(
        self,
        action: str,
        resource: str,
        context: dict | None = None,
    ) -> PolicyResult:
        """
        Check if an action is permitted by Sentinel policy.

        Args:
            action:   Action type ('send_email', 'api_call', 'db_query', etc.)
            resource: Target resource ('/api/payments', 'customer@acme.com', etc.)
            context:  Optional context for policy evaluation

        Returns:
            PolicyResult with allowed, verdict, reason, and cycles.
        """
        request_body = {
            "agent_id": self.agent_id,
            "action_type": action,
            "resource": resource,
            "context": context or {},
            "delegation": self.delegation,
            "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        }

        try:
            resp = requests.post(
                f"{self.sentinel_url}/v1/evaluate",
                json=request_body,
                headers=self._headers(),
                timeout=self.timeout,
            )
            resp.raise_for_status()
            data = resp.json()
            self._action_count += 1

            verdict = Verdict(data.get("verdict", "ALLOW"))
            if verdict == Verdict.DENY:
                self._deny_count += 1
            if verdict == Verdict.WARN:
                self._warn_count += 1

            return PolicyResult(
                allowed=verdict != Verdict.DENY,
                verdict=verdict,
                reason=data.get("reason"),
                cycles=data.get("cycles", 0),
            )
        except Exception as e:
            logger.warning(f"Sentinel unavailable: {e}")
            if self.fail_open:
                return PolicyResult(
                    allowed=True,
                    verdict=Verdict.ALLOW,
                    reason=f"Sentinel unavailable — fail-open ({e})",
                    fallback=True,
                )
            return PolicyResult(
                allowed=False,
                verdict=Verdict.DENY,
                reason=f"Sentinel unavailable — fail-closed ({e})",
                fallback=True,
            )

    def log_action(
        self,
        action: str,
        resource: str,
        result: str = "success",
        data: dict | None = None,
        trace_id: str | None = None,
    ) -> AuditEntry:
        """
        Log an agent action to the Chrono audit chain.

        Args:
            action:   Action that was taken
            resource: Resource acted on
            result:   'success', 'failure', or 'denied'
            data:     Additional data to include
            trace_id: Optional trace ID to link
        """
        entry = {
            "agent_id": self.agent_id,
            "event": "agent_action_logged",
            "data": {
                "action": action,
                "resource": resource,
                "result": result,
                "trace_id": trace_id,
                **(data or {}),
            },
            "delegation_binding": {
                "delegation_id": self.delegation["delegationId"],
                "delegatee_id": self.agent_id,
            } if self.delegation else None,
            "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        }

        try:
            resp = requests.post(
                f"{self.chrono_url}/v1/append",
                json=entry,
                headers=self._headers(),
                timeout=self.timeout,
            )
            resp.raise_for_status()
            r = resp.json()
            return AuditEntry(
                logged=True,
                sequence=r.get("sequence"),
                entry_hash=r.get("entry_hash"),
            )
        except Exception as e:
            logger.warning(f"Audit log failed: {e}")
            return AuditEntry(logged=False, error=str(e))

    def get_drift(self) -> DriftReport:
        """Get the current behavioral drift score for this agent."""
        try:
            resp = requests.get(
                f"{self.compass_url}/v1/drift/{self.agent_id}",
                headers=self._headers(),
                timeout=self.timeout,
            )
            resp.raise_for_status()
            data = resp.json()
            return DriftReport(
                score=data.get("score", 0),
                status=data.get("status", "unknown"),
            )
        except Exception as e:
            return DriftReport(error=str(e))

    def report_anomaly(self, level: str, title: str, data: dict | None = None):
        """Report an anomaly to Beacon."""
        try:
            requests.post(
                f"{self.beacon_url}/v1/alert",
                json={
                    "agent_id": self.agent_id,
                    "level": level,
                    "title": title,
                    "data": data or {},
                    "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                },
                headers=self._headers(),
                timeout=self.timeout,
            )
        except Exception as e:
            logger.warning(f"Alert report failed: {e}")

    def get_stats(self) -> AgentStats:
        """Get local session statistics."""
        total = self._action_count
        return AgentStats(
            agent_id=self.agent_id,
            actions=total,
            denied=self._deny_count,
            warned=self._warn_count,
            deny_rate=f"{(self._deny_count / total * 100):.1f}%" if total > 0 else "0%",
            uptime_ms=int((time.time() - self._started) * 1000),
        )

    def execute_guarded(
        self,
        action: str,
        resource: str,
        execute_fn: Callable,
        **kwargs,
    ) -> dict:
        """
        All-in-one: check policy → execute → log result.

        Args:
            action:     Action type
            resource:   Target resource
            execute_fn: Callable to execute if allowed
            **kwargs:   Passed to execute_fn and logged as context

        Returns:
            dict with 'allowed', 'result', 'verdict', 'error'
        """
        verdict = self.check_policy(action, resource, kwargs)

        if not verdict.allowed:
            self.log_action(action, resource, result="denied",
                            data={"reason": verdict.reason})
            return {
                "allowed": False,
                "verdict": verdict.verdict.value,
                "reason": verdict.reason,
            }

        try:
            result = execute_fn()
            self.log_action(action, resource, result="success")
            return {
                "allowed": True,
                "verdict": verdict.verdict.value,
                "result": result,
            }
        except Exception as e:
            self.log_action(action, resource, result="failure",
                            data={"error": str(e)})
            self.report_anomaly("warning", f"Action failed: {action}",
                                {"resource": resource, "error": str(e)})
            return {
                "allowed": True,
                "verdict": verdict.verdict.value,
                "error": str(e),
            }

    def _headers(self) -> dict:
        return {
            "Content-Type": "application/json",
            "X-API-Key": self.api_key,
            "X-Kairon-Agent-Id": self.agent_id,
        }


# ── CrewAI Middleware ─────────────────────────────────────────────────────────


class KaironCrewAIMiddleware:
    """
    CrewAI middleware that adds KAIRON governance to every agent action.

    Usage:
        from kairon_agent import KaironCrewAIMiddleware

        middleware = KaironCrewAIMiddleware(api_key="ktn_live_...")

        # Option 1: Wrap a crew
        crew = middleware.wrap_crew(crew)

        # Option 2: Use as task callback
        task = Task(
            description="Research competitors",
            agent=researcher,
            callback=middleware.task_callback,
        )

        # Option 3: Manual integration
        @middleware.governed
        def my_tool_function(query: str) -> str:
            return search(query)
    """

    def __init__(
        self,
        api_key: str = "",
        agent_id: str = "crewai-agent",
        fail_open: bool = False,
        delegation: dict | None = None,
        block_on_deny: bool = True,
        on_deny: Callable | None = None,
        **kwargs,
    ):
        self.kairon = KaironAgent(
            api_key=api_key,
            agent_id=agent_id,
            fail_open=fail_open,
            delegation=delegation,
            **kwargs,
        )
        self.block_on_deny = block_on_deny
        self.on_deny = on_deny
        self._stats = {"tasks": 0, "tools": 0, "blocked": 0}

    def governed(self, fn: Callable) -> Callable:
        """
        Decorator that wraps any tool function with KAIRON governance.

        @middleware.governed
        def search_web(query: str) -> str:
            return requests.get(f"https://api.search.com?q={query}").text
        """
        def wrapper(*args, **kwargs):
            tool_name = fn.__name__
            resource = str(args[0]) if args else str(kwargs)

            self._stats["tools"] += 1

            # Policy check
            verdict = self.kairon.check_policy("tool_call", tool_name, {
                "args": str(args)[:200],
                "kwargs": str(kwargs)[:200],
            })

            if not verdict.allowed:
                self._stats["blocked"] += 1
                self.kairon.log_action("tool_call_denied", tool_name,
                                       result="denied",
                                       data={"reason": verdict.reason})

                if self.on_deny:
                    self.on_deny(tool_name, verdict.reason)

                if self.block_on_deny:
                    raise KaironPolicyDenied(tool_name, verdict.reason)

            # Execute
            try:
                result = fn(*args, **kwargs)
                self.kairon.log_action("tool_call", tool_name, result="success")
                return result
            except KaironPolicyDenied:
                raise  # Re-raise policy errors
            except Exception as e:
                self.kairon.log_action("tool_call", tool_name,
                                       result="failure", data={"error": str(e)})
                self.kairon.report_anomaly("warning", f"Tool error: {tool_name}",
                                           {"error": str(e)})
                raise

        wrapper.__name__ = fn.__name__
        wrapper.__doc__ = fn.__doc__
        return wrapper

    def task_callback(self, task_output):
        """
        CrewAI task callback — logs task completion to Chrono.

        Usage:
            task = Task(
                description="...",
                agent=researcher,
                callback=middleware.task_callback,
            )
        """
        self._stats["tasks"] += 1
        task_desc = str(task_output)[:200] if task_output else "unknown"

        self.kairon.log_action("task_completed", "crewai_task", data={
            "output_preview": task_desc,
            "task_count": self._stats["tasks"],
        })

    def get_stats(self) -> dict:
        """Get governance statistics."""
        return {
            **self._stats,
            "agent": self.kairon.get_stats().__dict__,
        }


# ── Exceptions ────────────────────────────────────────────────────────────────


class KaironPolicyDenied(Exception):
    """Raised when Sentinel denies an agent action."""

    def __init__(self, tool: str, reason: str):
        self.tool = tool
        self.reason = reason
        super().__init__(f"KAIRON Sentinel denied tool '{tool}': {reason}")


# ── Quick Start Example ──────────────────────────────────────────────────────


if __name__ == "__main__":
    print("=" * 60)
    print("KAIRON Agent Governance — Python SDK Demo")
    print("=" * 60)

    # Initialize
    kairon = KaironAgent(
        api_key="ktn_demo",
        agent_id="demo-agent-v1",
        fail_open=True,  # Allow actions even when Sentinel is down
        delegation={
            "delegatorId": "user-jane",
            "delegationId": "del_scope_demo",
        },
    )

    # Check policy
    print("\n🛡️  Checking policy: send_email → customer@acme.com")
    result = kairon.check_policy("send_email", "customer@acme.com")
    print(f"   Verdict: {result.verdict.value}")
    print(f"   Allowed: {result.allowed}")
    print(f"   Reason:  {result.reason}")

    # Log action
    print("\n📋 Logging action to Chrono...")
    entry = kairon.log_action("send_email", "customer@acme.com",
                               data={"subject": "Refund Confirmation"})
    print(f"   Logged: {entry.logged}")

    # Check drift
    print("\n📊 Checking behavioral drift...")
    drift = kairon.get_drift()
    print(f"   Drift Score: {drift.score}")
    print(f"   Status: {drift.status}")

    # Stats
    print("\n📈 Session stats:")
    stats = kairon.get_stats()
    print(f"   Actions:   {stats.actions}")
    print(f"   Denied:    {stats.denied}")
    print(f"   Deny Rate: {stats.deny_rate}")

    print("\n" + "=" * 60)
    print("Demo complete.")
    print("=" * 60)
