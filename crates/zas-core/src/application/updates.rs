//! Knowing that a newer release exists. Zas only tells: it never installs anything.

use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use super::{Limits, Match, ScriptExecutor, SearchSource};
use crate::domain::{Action, Entry, EntryKind, Message, ProcessSpec, ResultId, Score};

/// The version of this build.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const LATEST: &str = "https://api.github.com/repos/Darkvus/zas/releases/latest";
const RELEASES: &str = "https://github.com/Darkvus/zas/releases/tag/v";
const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(15),
    max_output: 512 * 1024,
};
const WORDS: [&str; 4] = ["update", "updates", "actualizar", "actualizacion"];
/// Above what the launcher shows when nothing is typed, so it is seen.
const IDLE: u32 = 50;

/// `1.2.3` as numbers. Anything else is not a version Zas would announce.
fn numbers(version: &str) -> Option<Vec<u32>> {
    let parts: Vec<u32> = version
        .split('.')
        .map(|p| p.parse::<u32>().ok())
        .collect::<Option<_>>()?;
    (1..=3).contains(&parts.len()).then_some(parts)
}

/// Whether `latest` is a higher version than `current`.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (numbers(current), numbers(latest)) {
        (Some(mut a), Some(mut b)) => {
            a.resize(3, 0);
            b.resize(3, 0);
            b > a
        }
        _ => false,
    }
}

/// The version of the latest release, from what GitHub answers: `v0.6.0` is `0.6.0`.
pub fn parse_latest(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let tag = value.get("tag_name")?.as_str()?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    numbers(version).map(|_| version.to_owned())
}

/// Asks GitHub for the latest release. `Some` when it is newer than this build.
pub fn check(executor: &dyn ScriptExecutor) -> Result<Option<String>, String> {
    let spec = ProcessSpec {
        program: "curl.exe".into(),
        args: [
            "-fsSL",
            "--max-time",
            "10",
            "-A",
            "zas",
            "-H",
            "Accept: application/vnd.github+json",
            LATEST,
        ]
        .map(String::from)
        .into(),
        cwd: PathBuf::from("."),
    };
    let text = executor
        .execute(&spec, LIMITS, &|| false)
        .map_err(|error| format!("{error:?}"))?;
    let latest = parse_latest(&text).ok_or("GitHub's answer has no version")?;
    Ok(is_newer(CURRENT, &latest).then_some(latest))
}

/// What the last check found, as a source of results.
#[derive(Default)]
pub struct UpdateNotice {
    newer: RwLock<Option<String>>,
}

impl UpdateNotice {
    pub fn set(&self, version: Option<String>) {
        *self.newer.write().unwrap_or_else(PoisonError::into_inner) = version;
    }

    pub fn get(&self) -> Option<String> {
        self.newer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub struct UpdateSource {
    notice: Arc<UpdateNotice>,
}

impl UpdateSource {
    pub fn new(notice: Arc<UpdateNotice>) -> Self {
        Self { notice }
    }
}

impl SearchSource for UpdateSource {
    fn search(&self, query: &str) -> Vec<Match> {
        let query = query.trim();
        let asked = WORDS.iter().any(|w| w.starts_with(&query.to_lowercase()));
        if !query.is_empty() && !asked {
            return Vec::new();
        }
        let Some(version) = self.notice.get() else {
            return Vec::new();
        };
        let mut entry = Entry::new(
            ResultId("update:available".into()),
            format!("update:{version}"),
            EntryKind::Keyword,
            Action::OpenUrl {
                url: format!("{RELEASES}{version}"),
            },
        );
        entry.reason = Some(Message::new("update.available").with("version", &version));
        entry.hint = Some(Message::new("update.hint").with("current", CURRENT));
        entry.badge = Some("⇧".into());
        vec![Match {
            entry,
            score: Score(if query.is_empty() { IDLE } else { 9000 }),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_as_numbers() {
        assert!(is_newer("0.5.0", "0.6.0"));
        assert!(is_newer("0.9.0", "0.10.0"));
        assert!(is_newer("0.5.0", "1.0"));
        assert!(!is_newer("0.5.0", "0.5.0"));
        assert!(!is_newer("0.5.1", "0.5.0"));
        assert!(!is_newer("0.5.0", "garbage"));
        assert!(!is_newer("0.5.0", "0.6.0-beta"));
    }

    #[test]
    fn reads_the_tag_of_the_latest_release() {
        assert_eq!(
            parse_latest(r#"{"tag_name":"v0.6.0","name":"x"}"#).as_deref(),
            Some("0.6.0")
        );
        assert_eq!(
            parse_latest(r#"{"tag_name":"0.6.0"}"#).as_deref(),
            Some("0.6.0")
        );
        assert_eq!(parse_latest(r#"{"tag_name":"v0.6.0/../x"}"#), None);
        assert_eq!(parse_latest(r#"{"message":"Not Found"}"#), None);
        assert_eq!(parse_latest("not json"), None);
    }

    #[test]
    fn shows_the_notice_when_idle_or_asked_for_and_otherwise_stays_quiet() {
        let notice = Arc::new(UpdateNotice::default());
        let source = UpdateSource::new(Arc::clone(&notice));
        assert!(source.search("").is_empty());
        notice.set(Some("0.6.0".into()));
        let idle = source.search("");
        assert_eq!(idle.len(), 1);
        assert_eq!(
            idle[0].entry.action,
            Action::OpenUrl {
                url: "https://github.com/Darkvus/zas/releases/tag/v0.6.0".into()
            }
        );
        assert_eq!(source.search("upd").len(), 1);
        assert_eq!(source.search("actualiz").len(), 1);
        assert!(source.search("calc").is_empty());
    }

    /// Asks GitHub for real, with the `curl.exe` of Windows: `-- --ignored` on Windows.
    #[test]
    #[ignore = "uses the network and needs curl.exe"]
    fn asks_github_for_the_latest_release() {
        let found = check(&crate::infrastructure::StdExecutor);
        println!("{found:?}");
        // This build is the latest, or older than it.
        assert!(found.is_ok(), "{found:?}");
    }
}
