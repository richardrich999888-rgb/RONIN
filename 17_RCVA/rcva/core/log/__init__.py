"""core.log — Append-only receipt log (Phase 2, Task 2.2)."""
from .appender import LogAppender, recover_log, LogEntry
from .head import HeadPointer, build_head_pointer, write_head_pointer, read_head_pointer, verify_head_pointer

__all__ = [
    "LogAppender",
    "recover_log",
    "LogEntry",
    "HeadPointer",
    "build_head_pointer",
    "write_head_pointer",
    "read_head_pointer",
    "verify_head_pointer",
]
