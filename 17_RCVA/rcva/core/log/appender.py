"""
core/log/appender.py — Local append-only receipt log (Phase 2, Task 2.2).

Design principles:
  - One file per day under var/log/receipts/YYYY/MM/DD/.
  - Each record is length-prefixed: 4-byte big-endian uint32 followed by
    the CBOR-encoded receipt bytes.  This framing lets recovery truncate a
    partial tail record after a crash.
  - Writes use O_APPEND (opened once, held open).  The OS guarantees that
    a single write() call is atomic up to PIPE_BUF; for larger records we
    write the length prefix and the body in one os.write() call via a
    pre-assembled buffer to minimise the window for partial writes.
  - No database.  Plain files.
  - File names are deterministic: YYYYMMDD_receipts.log.

Recovery:
  - recover_log() reads a log file left-to-right, returning all complete
    records.  A partial final record (file ends mid-frame) is silently
    dropped; recovery yields a valid prefix that passes chain validation.

Daily head pointer:
  - Managed in core/log/head.py (separate file, sealed once per day).
"""

from __future__ import annotations

import os
import struct
from dataclasses import dataclass
from datetime import date, datetime, timezone
from pathlib import Path
from typing import Iterator, Optional

# Length prefix: 4-byte big-endian unsigned int.
_LEN_FMT = ">I"
_LEN_SIZE = 4


def _log_dir(base_dir: str | Path, day: date) -> Path:
    return Path(base_dir) / day.strftime("%Y/%m/%d")


def _log_filename(day: date) -> str:
    return day.strftime("%Y%m%d") + "_receipts.log"


def _today_utc() -> date:
    return datetime.now(tz=timezone.utc).date()


@dataclass
class LogEntry:
    """A single decoded log record."""
    sequence: int      # 0-based position in this file
    data: bytes        # raw CBOR-encoded receipt bytes


class LogAppender:
    """
    Appends CBOR-encoded receipts to the daily log file.

    Thread-safety: not required; single-writer assumption per Task 2.2.
    """

    def __init__(self, base_dir: str | Path) -> None:
        self._base = Path(base_dir)
        self._day: Optional[date] = None
        self._fd: Optional[int] = None
        self._seq: int = 0

    def _open_for_day(self, day: date) -> None:
        if self._fd is not None:
            os.close(self._fd)
            self._fd = None

        log_dir = _log_dir(self._base, day)
        log_dir.mkdir(parents=True, exist_ok=True)
        log_path = log_dir / _log_filename(day)

        # Count existing records so sequence numbers are correct.
        if log_path.exists():
            self._seq = sum(1 for _ in _iter_records(log_path))
        else:
            self._seq = 0

        self._fd = os.open(
            str(log_path),
            os.O_WRONLY | os.O_CREAT | os.O_APPEND,
            0o644,
        )
        self._day = day

    def append(self, receipt_cbor: bytes, *, day: Optional[date] = None) -> int:
        """
        Append one CBOR-encoded receipt.  Returns the sequence number (0-based).

        day: override the UTC date; defaults to today.  Used in tests.
        """
        today = day or _today_utc()
        if self._day != today:
            self._open_for_day(today)

        # Assemble length prefix + body in one buffer.
        frame = struct.pack(_LEN_FMT, len(receipt_cbor)) + receipt_cbor
        os.write(self._fd, frame)

        seq = self._seq
        self._seq += 1
        return seq

    def close(self) -> None:
        if self._fd is not None:
            os.close(self._fd)
            self._fd = None

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def log_path(self, day: Optional[date] = None) -> Path:
        """Return the Path for the log file for day (default: today)."""
        d = day or _today_utc()
        return _log_dir(self._base, d) / _log_filename(d)


# ── Reading / recovery ───────────────────────────────────────────────────────

def _iter_records(log_path: Path) -> Iterator[bytes]:
    """
    Iterate over complete records in a log file.
    Stops at the first incomplete (truncated) record without raising.
    """
    with open(log_path, "rb") as fh:
        seq = 0
        while True:
            header = fh.read(_LEN_SIZE)
            if len(header) == 0:
                break  # clean EOF
            if len(header) < _LEN_SIZE:
                break  # partial length prefix — truncated tail, stop
            (length,) = struct.unpack(_LEN_FMT, header)
            body = fh.read(length)
            if len(body) < length:
                break  # partial body — truncated tail, stop
            yield body
            seq += 1


def recover_log(log_path: str | Path) -> list[LogEntry]:
    """
    Read all complete records from a log file.

    Returns a list of LogEntry in append order.  A partial tail record
    (crash mid-write) is silently dropped.
    """
    path = Path(log_path)
    if not path.exists():
        return []
    return [
        LogEntry(sequence=i, data=data)
        for i, data in enumerate(_iter_records(path))
    ]


def read_log(base_dir: str | Path, day: date) -> list[LogEntry]:
    """Read all complete log entries for a given day."""
    log_path = _log_dir(base_dir, day) / _log_filename(day)
    return recover_log(log_path)
