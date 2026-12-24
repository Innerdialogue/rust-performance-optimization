//! Renders access-log entries as CSV-style lines.

use std::fmt::Write;

/// One access-log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    /// Unix timestamp in seconds.
    pub ts: u64,
    /// Log level label.
    pub level: &'a str,
    /// Log message.
    pub message: &'a str,
}

/// Renders `entries` as `ts,level,message` lines, each ending with a newline.
pub fn render_log(entries: &[Entry<'_>]) -> String {
    // Upper bound: decimal `u64` is at most 20 digits, plus two commas and a newline.
    let capacity = entries
        .iter()
        .map(|entry| entry.level.len() + entry.message.len() + 23)
        .sum();
    let mut out = String::with_capacity(capacity);
    for entry in entries {
        // Writes straight into the pre-sized output buffer: no per-line `String`.
        let _ = writeln!(out, "{},{},{}", entry.ts, entry.level, entry.message);
    }
    out
}
