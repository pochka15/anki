//! What the agent commands changed, kept in `agent-log.jsonl` so `undo` can reverse it later, also from another session.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The entries kept; the oldest are dropped.
const KEEP: usize = 200;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub n: u64,
    pub at: u64,
    pub op: String,
    pub summary: String,
    pub undone: bool,
    /// What `undo` needs: the cards as they were before.
    pub data: Value,
}

impl Entry {
    pub fn to_json(&self) -> Value {
        json!({"n": self.n, "at": self.at, "op": self.op, "summary": self.summary, "undone": self.undone, "data": self.data})
    }

    fn from_json(v: &Value) -> Option<Entry> {
        Some(Entry {
            n: v["n"].as_u64()?,
            at: v["at"].as_u64().unwrap_or(0),
            op: v["op"].as_str()?.to_string(),
            summary: v["summary"].as_str().unwrap_or("").to_string(),
            undone: v["undone"].as_bool().unwrap_or(false),
            data: v["data"].clone(),
        })
    }
}

pub struct Ledger {
    path: PathBuf,
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "just now", "5m ago", "3h ago", "2d ago".
pub fn ago(seconds: u64) -> String {
    match seconds {
        0..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", seconds / 60),
        3600..=86399 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}

impl Ledger {
    pub fn new(home: &Path) -> Self {
        Ledger {
            path: home.join("agent-log.jsonl"),
        }
    }

    /// Oldest first. A missing file is an empty ledger; lines that do not parse are skipped.
    pub fn list(&self) -> Vec<Entry> {
        std::fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter_map(|v| Entry::from_json(&v))
            .collect()
    }

    fn save(&self, entries: &[Entry]) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        }
        let text: String = entries.iter().map(|e| format!("{}\n", e.to_json())).collect();
        std::fs::write(&self.path, text).map_err(|e| format!("writing {}: {e}", self.path.display()))
    }

    /// Adds an entry and returns its number.
    pub fn append(&self, op: &str, summary: &str, data: Value) -> Result<u64, String> {
        let mut entries = self.list();
        let n = entries.last().map_or(1, |e| e.n + 1);
        entries.push(Entry {
            n,
            at: now_secs(),
            op: op.to_string(),
            summary: summary.to_string(),
            undone: false,
            data,
        });
        let skip = entries.len().saturating_sub(KEEP);
        self.save(&entries[skip..])?;
        Ok(n)
    }

    pub fn mark_undone(&self, n: u64) -> Result<(), String> {
        let mut entries = self.list();
        if let Some(entry) = entries.iter_mut().find(|e| e.n == n) {
            entry.undone = true;
        }
        self.save(&entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("anki-repl-ledger-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn entries_are_numbered_kept_in_order_and_can_be_marked_undone() {
        let home = dir("basic");
        let ledger = Ledger::new(&home);
        assert!(ledger.list().is_empty());
        assert_eq!(ledger.append("set", "a", json!({"x": 1})).unwrap(), 1);
        assert_eq!(ledger.append("rm", "b", json!({})).unwrap(), 2);
        ledger.mark_undone(1).unwrap();
        let entries = Ledger::new(&home).list();
        assert_eq!(entries.iter().map(|e| e.n).collect::<Vec<_>>(), [1, 2]);
        assert!(entries[0].undone && !entries[1].undone);
        assert_eq!(entries[0].data["x"], 1);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn broken_lines_are_skipped_and_the_oldest_entries_are_dropped() {
        let home = dir("trim");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("agent-log.jsonl"), "not json\n").unwrap();
        let ledger = Ledger::new(&home);
        for i in 0..KEEP + 5 {
            ledger.append("set", &i.to_string(), json!({})).unwrap();
        }
        let entries = ledger.list();
        assert_eq!(entries.len(), KEEP);
        assert_eq!(entries.last().unwrap().n, (KEEP + 5) as u64);
        assert_eq!(entries[0].n, 6);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn ago_rounds_down() {
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(120), "2m ago");
        assert_eq!(ago(7300), "2h ago");
        assert_eq!(ago(200_000), "2d ago");
    }
}
