//! `file report`: finds files through Everything's command-line client (`es.exe`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{Limits, Match, ScriptExecutor, SearchSource};
use crate::domain::{Action, Entry, EntryKind, Message, ProcessSpec, ResultId, Score};

const WORDS: [&str; 4] = ["file", "files", "archivo", "archivos"];
const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(3),
    max_output: 256 * 1024,
};
const MAX_RESULTS: usize = 10;
const DOWNLOAD: &str = "https://www.voidtools.com/downloads/";
/// Where the Everything installer puts the client when it is not on the PATH.
const INSTALLED: &str = r"C:\Program Files\Everything\es.exe";

pub struct FileSource {
    executor: Arc<dyn ScriptExecutor>,
}

impl FileSource {
    pub fn new(executor: Arc<dyn ScriptExecutor>) -> Self {
        Self { executor }
    }

    fn ask(&self, terms: &[&str]) -> Option<String> {
        ["es.exe", INSTALLED].into_iter().find_map(|program| {
            let mut args = vec!["-n".to_owned(), MAX_RESULTS.to_string()];
            args.extend(["-sort".to_owned(), "date-modified-descending".to_owned()]);
            args.extend(terms.iter().map(|t| (*t).to_owned()));
            let spec = ProcessSpec {
                program: program.into(),
                args,
                cwd: PathBuf::from("."),
            };
            self.executor.execute(&spec, LIMITS, &|| false).ok()
        })
    }
}

/// The words after the keyword, when the query starts with one.
fn wanted(query: &str) -> Option<&str> {
    let (word, rest) = query
        .trim_start()
        .split_once(char::is_whitespace)
        .unwrap_or((query.trim(), ""));
    WORDS
        .iter()
        .any(|w| w.eq_ignore_ascii_case(word))
        .then_some(rest.trim())
}

/// Splits a Windows path into the file name and its folder.
fn split(path: &str) -> (&str, &str) {
    match path.rsplit_once('\\') {
        Some((folder, name)) if !name.is_empty() => (name, folder),
        _ => (path, ""),
    }
}

fn missing() -> Match {
    let mut entry = Entry::new(
        ResultId("files:missing".into()),
        "files:missing".into(),
        EntryKind::Keyword,
        Action::OpenUrl {
            url: DOWNLOAD.into(),
        },
    );
    entry.reason = Some(Message::new("files.missing"));
    entry.hint = Some(Message::new("files.missingHint"));
    entry.badge = Some("🔍".into());
    Match {
        entry,
        score: Score(9000),
    }
}

impl SearchSource for FileSource {
    fn claims(&self, query: &str) -> bool {
        wanted(query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some(text) = wanted(query) else {
            return Vec::new();
        };
        // A word with a dash would be read as a switch of es.exe.
        let terms: Vec<&str> = text
            .split_whitespace()
            .filter(|t| !t.starts_with('-') && !t.starts_with('/'))
            .collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let Some(output) = self.ask(&terms) else {
            return vec![missing()];
        };
        output
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(MAX_RESULTS)
            .enumerate()
            .map(|(rank, path)| {
                let (name, folder) = split(path);
                let mut entry = Entry::new(
                    ResultId(format!("file:{path}")),
                    name.to_owned(),
                    EntryKind::File,
                    Action::OpenPath { path: path.into() },
                );
                entry.subtitle = Some(folder.to_owned());
                entry.badge = Some("▤".into());
                entry.alternatives = vec![Action::Copy { text: path.into() }];
                Match {
                    entry,
                    score: Score(9000 - u32::try_from(rank).unwrap_or(0)),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{ExecError, RunEnd, StreamKind};
    use std::sync::Mutex;

    struct Es {
        reply: Option<&'static str>,
        seen: Mutex<Vec<Vec<String>>>,
    }

    impl ScriptExecutor for Es {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _: Limits,
            _: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            self.seen.lock().unwrap().push(spec.args.clone());
            self.reply
                .map(str::to_owned)
                .ok_or_else(|| ExecError::CannotStart("es.exe".into()))
        }
        fn start(&self, _: &ProcessSpec) -> Result<(), String> {
            unreachable!()
        }
        fn stream(
            &self,
            _: &ProcessSpec,
            _: usize,
            _: &mut (dyn FnMut(StreamKind, &str) + Send),
            _: &(dyn Fn() -> bool + Sync),
        ) -> RunEnd {
            unreachable!()
        }
    }

    fn source(reply: Option<&'static str>) -> (FileSource, Arc<Es>) {
        let es = Arc::new(Es {
            reply,
            seen: Mutex::default(),
        });
        (FileSource::new(es.clone()), es)
    }

    #[test]
    fn only_the_keyword_claims_the_query() {
        let (s, _) = source(None);
        assert!(s.claims("file report"));
        assert!(s.claims("archivo"));
        assert!(!s.claims("filezilla"));
    }

    #[test]
    fn lists_files_with_their_folder() {
        let (s, _) = source(Some("C:\\Docs\\report.pdf\r\nD:\\x.txt\r\n"));
        let found = s.search("file report");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].entry.title, "report.pdf");
        assert_eq!(found[0].entry.subtitle.as_deref(), Some("C:\\Docs"));
        assert!(found[0].score > found[1].score);
    }

    #[test]
    fn without_everything_there_is_one_hint() {
        let (s, _) = source(None);
        let found = s.search("file report");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.id.0, "files:missing");
    }

    #[test]
    fn switches_typed_by_the_user_never_reach_the_client() {
        let (s, es) = source(Some(""));
        s.search("file -rename /a report");
        let seen = es.seen.lock().unwrap();
        assert!(seen[0].ends_with(&["report".to_owned()]));
        assert!(!seen[0].iter().any(|a| a == "-rename" || a == "/a"));
    }

    #[test]
    fn nothing_to_search_asks_nothing() {
        let (s, es) = source(Some(""));
        assert!(s.search("file").is_empty());
        assert!(es.seen.lock().unwrap().is_empty());
    }
}
