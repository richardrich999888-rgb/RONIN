"""
Decay scheduler: apply Φ decay on interval (e.g. hourly).

For MVP: call decay_all_phi(erl) from cron or a simple loop.
Production: n8n / cron -> POST /phi/decay-all.
"""

import time
from typing import Optional

from aeon.erl import ERL
from aeon.protocol import decay_all_phi
from aeon.types import DECAY_RATE_LAMBDA


def run_decay_loop(
    erl: ERL,
    interval_seconds: float = 3600.0,
    lambda_per_day: float = DECAY_RATE_LAMBDA,
    stop_after: Optional[int] = None,
) -> None:
    """
    Loop: every interval_seconds, call decay_all_phi(erl).
    stop_after: max iterations (None = forever).
    """
    n = 0
    while stop_after is None or n < stop_after:
        decay_all_phi(erl, lambda_per_day=lambda_per_day)
        n += 1
        time.sleep(interval_seconds)
