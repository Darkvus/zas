//! What the user picks often and lately moves up. Stored on this PC only.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: u64 = 24 * 60 * 60;
/// Never enough to lift a result over a better kind of match (see `matching`).
const MAX_BOOST: u32 = 900;
const KEPT: usize = 500;

pub struct Usage {
    path: Option<PathBuf>,
    stats: Mutex<HashMap<String, (u32, u64)>>,
    now: fn() -> u64,
}

fn clock() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Usage {
    /// Kept in memory only.
    pub fn in_memory() -> Self {
        Self {
            path: None,
            stats: Mutex::default(),
            now: clock,
        }
    }

    /// Reads `path` if it is there; a file that cannot be read starts afresh.
    pub fn open(path: PathBuf) -> Self {
        let stats = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            stats: Mutex::new(stats),
            now: clock,
        }
    }

    /// Extra score for `id`: 40 per use up to 15, plus a bonus for a recent one.
    pub fn boost(&self, id: &str) -> u32 {
        let stats = self.stats.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(&(count, last)) = stats.get(id) else {
            return 0;
        };
        let age = (self.now)().saturating_sub(last);
        let recent = match age {
            a if a < DAY => 300,
            a if a < 7 * DAY => 150,
            _ => 0,
        };
        (count.min(15) * 40 + recent).min(MAX_BOOST)
    }

    pub fn record(&self, id: &str) {
        let mut stats = self.stats.lock().unwrap_or_else(PoisonError::into_inner);
        let now = (self.now)();
        let entry = stats.entry(id.to_owned()).or_insert((0, now));
        entry.0 = entry.0.saturating_add(1);
        entry.1 = now;
        if stats.len() > KEPT {
            let mut by_age: Vec<_> = stats.iter().map(|(k, v)| (v.1, k.clone())).collect();
            by_age.sort();
            for (_, key) in by_age.into_iter().take(stats.len() - KEPT) {
                stats.remove(&key);
            }
        }
        if let (Some(path), Ok(text)) = (&self.path, serde_json::to_string(&*stats)) {
            // Losing a count is no reason to bother the user.
            if let Err(error) = fs::write(path, text) {
                eprintln!("Cannot save the usage counts: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now: fn() -> u64) -> Usage {
        Usage {
            now,
            ..Usage::in_memory()
        }
    }

    #[test]
    fn what_was_never_used_gets_nothing() {
        assert_eq!(Usage::in_memory().boost("a"), 0);
    }

    #[test]
    fn use_and_recency_raise_the_boost_but_not_past_the_cap() {
        let usage = at(|| 1_000_000);
        usage.record("a");
        let once = usage.boost("a");
        usage.record("a");
        assert!(usage.boost("a") > once);
        for _ in 0..100 {
            usage.record("b");
        }
        assert_eq!(usage.boost("b"), MAX_BOOST);
    }

    #[test]
    fn an_old_use_counts_less_than_a_recent_one() {
        let usage = at(|| 1_000_000);
        usage.stats.lock().unwrap().insert("old".into(), (1, 0));
        usage
            .stats
            .lock()
            .unwrap()
            .insert("new".into(), (1, 999_999));
        assert!(usage.boost("new") > usage.boost("old"));
    }

    #[test]
    fn counts_survive_a_restart() {
        let path = std::env::temp_dir().join(format!("zas-usage-{}.json", std::process::id()));
        Usage::open(path.clone()).record("app:x");
        let again = Usage::open(path.clone());
        assert!(again.boost("app:x") > 0);
        fs::remove_file(path).ok();
    }
}
