//! The file that keeps the last exchange rates, so that Zas asks for them at most
//! once a day.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How long a saved file is used without asking again.
pub const MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// A saved file is fresh when it is younger than `MAX_AGE`. A file from the future
/// (a clock that was changed) is not.
pub fn is_fresh(saved: SystemTime, now: SystemTime) -> bool {
    now.duration_since(saved).is_ok_and(|age| age < MAX_AGE)
}

pub struct RateCache {
    path: PathBuf,
}

impl RateCache {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What the file holds and when it was written.
    pub fn read(&self) -> Option<(String, SystemTime)> {
        let text = fs::read_to_string(&self.path).ok()?;
        let saved = fs::metadata(&self.path).and_then(|m| m.modified()).ok()?;
        Some((text, saved))
    }

    pub fn write(&self, text: &str) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(&self.path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_fresh_for_a_day() {
        let saved = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert!(is_fresh(saved, saved));
        assert!(is_fresh(saved, saved + Duration::from_secs(86_399)));
        assert!(!is_fresh(saved, saved + Duration::from_secs(86_400)));
        assert!(!is_fresh(saved + Duration::from_secs(5), saved));
    }

    #[test]
    fn writes_and_reads_back() {
        let directory = std::env::temp_dir().join(format!("zas-rates-{}", std::process::id()));
        let cache = RateCache::new(directory.join("inner").join("rates.xml"));
        assert_eq!(cache.read(), None);
        cache.write("<xml/>").unwrap();
        let (text, saved) = cache.read().unwrap();
        assert_eq!(text, "<xml/>");
        assert!(is_fresh(saved, SystemTime::now()));
        fs::remove_dir_all(&directory).unwrap();
    }
}
