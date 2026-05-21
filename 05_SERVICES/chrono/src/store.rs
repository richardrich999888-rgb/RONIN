//! Append-only JSONL file storage for audit trace entries.
//!
//! One file per trace: `$CHRONO_LOG_DIR/{trace_id}.jsonl`
//! Each line is a JSON-serialised `LogEntry`.
//!
//! Invariants upheld by this module:
//!   • Files are opened with O_APPEND — writes never overwrite existing data.
//!   • `data_json` stores the exact compact JSON string used when computing
//!     `entry_hash`, ensuring verification is stable across serde versions.
//!   • On startup, `recover_all` re-reads every JSONL file so the in-memory
//!     `TraceHead` cache is consistent with disk after a crash or restart.

use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::models::DelegationBinding;

// ── Log entry (one line in the JSONL file) ────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub trace_id: String,
    pub sequence: u64,
    pub event: String,
    /// Human-readable data object.
    pub data: serde_json::Value,
    /// Exact compact JSON of `data` used when computing `entry_hash`.
    /// Always read this field for hash verification — do NOT re-serialise `data`.
    pub data_json: String,
    pub previous_hash: String,
    pub entry_hash: String,
    pub appended_at: String,
    /// If present, its compact JSON was included in the entry hash (NM-A4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegation_binding: Option<DelegationBinding>,
}

// ── In-memory trace state ─────────────────────────────────────────────────────

/// Per-trace state kept in memory to avoid re-reading the file on every append.
#[derive(Debug, Clone)]
pub struct TraceHead {
    /// The sequence number of the most recently appended entry.
    /// 0 means the trace has been begun but nothing appended yet.
    pub sequence: u64,
    /// Entry hash of the most recent entry (or "GENESIS" if none).
    pub last_hash: String,
}

// ── Disk operations ───────────────────────────────────────────────────────────

fn trace_path(log_dir: &Path, trace_id: &str) -> PathBuf {
    // Defense-in-depth: enforce UUID format at the storage boundary, not just at the
    // HTTP boundary. This prevents future callers from accidentally bypassing the check.
    assert!(
        uuid::Uuid::parse_str(trace_id).is_ok(),
        "BUG: trace_id must be a valid UUID to prevent path traversal, got: {trace_id:?}"
    );
    log_dir.join(format!("{trace_id}.jsonl"))
}

/// Append one entry to the trace's JSONL file.
/// Creates the file if it does not exist.
/// Never overwrites or truncates existing content.
pub fn append_to_disk(log_dir: &Path, entry: &LogEntry) -> io::Result<()> {
    let path = trace_path(log_dir, &entry.trace_id);
    let line =
        serde_json::to_string(entry).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;

    writeln!(file, "{line}")?;
    file.flush()?;
    Ok(())
}

/// Read every entry from a trace's JSONL file, in order.
pub fn read_all(log_dir: &Path, trace_id: &str) -> io::Result<Vec<LogEntry>> {
    let path = trace_path(log_dir, trace_id);
    let file = File::open(&path)?;
    let reader = BufReader::new(file);

    let mut entries = Vec::new();
    for (line_no, line_result) in reader.lines().enumerate() {
        let line = line_result?;
        if line.trim().is_empty() {
            continue;
        }
        let entry: LogEntry = serde_json::from_str(&line).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {e}", line_no + 1),
            )
        })?;
        entries.push(entry);
    }
    Ok(entries)
}

/// Read every entry from a JSONL file by its full path.
/// Used by the hash lookup handler to scan arbitrary trace files.
pub fn read_all_path(path: &Path) -> io::Result<Vec<LogEntry>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for (line_no, line_result) in reader.lines().enumerate() {
        let line = line_result?;
        if line.trim().is_empty() {
            continue;
        }
        let entry: LogEntry = serde_json::from_str(&line).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line {}: {e}", line_no + 1),
            )
        })?;
        entries.push(entry);
    }
    Ok(entries)
}

/// Returns `true` if the trace has a JSONL file on disk (even if empty).
pub fn trace_exists(log_dir: &Path, trace_id: &str) -> bool {
    trace_path(log_dir, trace_id).exists()
}

// ── Startup recovery ──────────────────────────────────────────────────────────

/// Scan `log_dir` for all `*.jsonl` files and rebuild `TraceHead` for each.
/// Called once at startup so the in-memory cache matches disk state.
pub fn recover_all(log_dir: &Path) -> io::Result<HashMap<String, TraceHead>> {
    let mut map = HashMap::new();

    let dir_iter = match fs::read_dir(log_dir) {
        Ok(it) => it,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(map),
        Err(e) => return Err(e),
    };

    for entry in dir_iter {
        let entry = entry?;
        let path = entry.path();

        let is_jsonl = path
            .extension()
            .and_then(|e| e.to_str())
            .map_or(false, |e| e == "jsonl");

        if !is_jsonl {
            continue;
        }

        let trace_id = match path.file_stem().and_then(|s| s.to_str()) {
            Some(id) if uuid::Uuid::parse_str(id).is_ok() => id.to_owned(),
            _ => continue, // skip files whose names are not valid UUIDs
        };

        match recover_trace_head(log_dir, &trace_id) {
            Ok(Some(head)) => {
                tracing::debug!(
                    trace_id = %trace_id,
                    sequence = head.sequence,
                    "recovered trace from disk"
                );
                map.insert(trace_id, head);
            }
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(trace_id = %trace_id, error = %e, "skipping corrupt trace file");
            }
        }
    }

    Ok(map)
}

fn recover_trace_head(log_dir: &Path, trace_id: &str) -> io::Result<Option<TraceHead>> {
    let entries = read_all(log_dir, trace_id)?;
    Ok(entries.last().map(|last| TraceHead {
        sequence: last.sequence,
        last_hash: last.entry_hash.clone(),
    }))
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{compute_entry_hash, GENESIS};

    fn make_entry(
        trace_id: &str,
        seq: u64,
        event: &str,
        data: serde_json::Value,
        prev_hash: &str,
    ) -> LogEntry {
        let data_json = serde_json::to_string(&data).unwrap();
        let hash = compute_entry_hash(seq, event, &data_json, prev_hash, None);
        LogEntry {
            trace_id: trace_id.to_owned(),
            sequence: seq,
            event: event.to_owned(),
            data,
            data_json,
            previous_hash: prev_hash.to_owned(),
            entry_hash: hash,
            appended_at: "2026-03-21T00:00:00Z".to_owned(),
            delegation_binding: None,
        }
    }

    // ── Test 1: Begin trace → append 3 entries → read back → verify chain ──────

    #[test]
    fn test_append_and_read_three_entries() {
        let dir = tempfile::tempdir().unwrap();
        let trace_id = "aaaaaaaa-0000-0000-0000-000000000001";

        let e1 = make_entry(
            trace_id,
            1,
            "prism_score",
            serde_json::json!({"score":0.1}),
            GENESIS,
        );
        let e2 = make_entry(
            trace_id,
            2,
            "aip_verified",
            serde_json::json!({"ok":true}),
            &e1.entry_hash,
        );
        let e3 = make_entry(
            trace_id,
            3,
            "ccvl_score",
            serde_json::json!({"score":0.85}),
            &e2.entry_hash,
        );

        append_to_disk(dir.path(), &e1).unwrap();
        append_to_disk(dir.path(), &e2).unwrap();
        append_to_disk(dir.path(), &e3).unwrap();

        let entries = read_all(dir.path(), trace_id).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].sequence, 1);
        assert_eq!(entries[2].sequence, 3);

        // Verify the chain using chain module
        let result = crate::chain::verify_chain(&entries);
        assert!(result.valid, "chain must be valid after honest writes");
        assert_eq!(result.entries, 3);
        assert!(result.broken_at_sequence.is_none());
    }

    // ── Test 2: Tamper entry on disk → verify detects at correct sequence ────────

    #[test]
    fn test_disk_tamper_detected() {
        let dir = tempfile::tempdir().unwrap();
        let trace_id = "aaaaaaaa-0000-0000-0000-000000000002";

        let e1 = make_entry(trace_id, 1, "begin", serde_json::json!({}), GENESIS);
        let e2 = make_entry(
            trace_id,
            2,
            "step",
            serde_json::json!({"x":42}),
            &e1.entry_hash,
        );
        let e3 = make_entry(trace_id, 3, "end", serde_json::json!({}), &e2.entry_hash);

        append_to_disk(dir.path(), &e1).unwrap();
        append_to_disk(dir.path(), &e2).unwrap();
        append_to_disk(dir.path(), &e3).unwrap();

        // Directly tamper line 2 of the JSONL file (entry at sequence=2).
        let path = dir.path().join(format!("{trace_id}.jsonl"));
        let original = fs::read_to_string(&path).unwrap();
        // Replace the first occurrence of "step" (the event in entry 2)
        let tampered = original.replacen(r#""event":"step""#, r#""event":"TAMPERED""#, 1);
        assert_ne!(original, tampered, "tamper string must differ");
        fs::write(&path, tampered).unwrap();

        // Read back and verify
        let entries = read_all(dir.path(), trace_id).unwrap();
        let result = crate::chain::verify_chain(&entries);

        assert!(!result.valid, "tampered chain must not be valid");
        assert_eq!(result.broken_at_sequence, Some(2), "broken at sequence 2");
    }

    // ── Test 3: Recovery rebuilds TraceHead from disk ──────────────────────────

    #[test]
    fn test_recovery_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        let trace_id = "aaaaaaaa-0000-0000-0000-000000000003";

        let e1 = make_entry(trace_id, 1, "ev1", serde_json::json!({}), GENESIS);
        let e2 = make_entry(trace_id, 2, "ev2", serde_json::json!({}), &e1.entry_hash);
        append_to_disk(dir.path(), &e1).unwrap();
        append_to_disk(dir.path(), &e2).unwrap();

        let recovered = recover_all(dir.path()).unwrap();
        let head = recovered.get(trace_id).expect("trace must be recovered");
        assert_eq!(head.sequence, 2);
        assert_eq!(head.last_hash, e2.entry_hash);
    }

    // ── Test 4: Append is idempotent-safe (no overwrite on re-run) ─────────────

    #[test]
    fn test_append_only_never_truncates() {
        let dir = tempfile::tempdir().unwrap();
        let trace_id = "aaaaaaaa-0000-0000-0000-000000000004";

        let e1 = make_entry(trace_id, 1, "ev1", serde_json::json!({}), GENESIS);
        append_to_disk(dir.path(), &e1).unwrap();

        let size_after_1 = fs::metadata(dir.path().join(format!("{trace_id}.jsonl")))
            .unwrap()
            .len();

        let e2 = make_entry(trace_id, 2, "ev2", serde_json::json!({}), &e1.entry_hash);
        append_to_disk(dir.path(), &e2).unwrap();

        let size_after_2 = fs::metadata(dir.path().join(format!("{trace_id}.jsonl")))
            .unwrap()
            .len();

        assert!(size_after_2 > size_after_1, "file must grow, never shrink");

        let entries = read_all(dir.path(), trace_id).unwrap();
        assert_eq!(entries.len(), 2);
    }
}
