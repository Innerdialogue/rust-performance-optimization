//! Renders access-log entries as CSV-style lines.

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
    let mut out = String::new();
    for entry in entries {
        // Hot-loop allocation: builds a throwaway `String` per entry, and the
        // output buffer grows from empty with repeated reallocations.
        let line = format!("{},{},{}\n", entry.ts, entry.level, entry.message);
        out.push_str(&line);
    }
    out
}
