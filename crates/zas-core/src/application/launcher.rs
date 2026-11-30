use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::domain::{normalize, Action, Entry, Message, ResultId, Score};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub entry: Entry,
    pub score: Score,
}

/// A provider of results. Adding a source does not change the search use case.
pub trait SearchSource: Send + Sync {
    fn search(&self, query: &str) -> Vec<Match>;
}

/// Performs an action on the host system.
pub trait ActionRunner: Send + Sync {
    fn run(&self, action: &Action) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The id was not part of the latest search.
    UnknownResult,
    Failed(String),
}

impl RunError {
    pub fn message(&self) -> Message {
        match self {
            RunError::UnknownResult => Message::new("error.unknownResult"),
            RunError::Failed(reason) => Message::new("error.runFailed").with("reason", reason),
        }
    }
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::UnknownResult => f.write_str("That result is no longer available."),
            RunError::Failed(reason) => write!(f, "Could not run it: {reason}"),
        }
    }
}

impl std::error::Error for RunError {}

pub struct Launcher {
    sources: Vec<Arc<dyn SearchSource>>,
    runner: Box<dyn ActionRunner>,
    offered: Mutex<HashMap<ResultId, Action>>,
}

impl Launcher {
    pub fn new(sources: Vec<Arc<dyn SearchSource>>, runner: Box<dyn ActionRunner>) -> Self {
        Self {
            sources,
            runner,
            offered: Mutex::new(HashMap::new()),
        }
    }

    /// Best results first, at most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Entry> {
        let mut matches: Vec<Match> = self
            .sources
            .iter()
            .flat_map(|source| source.search(query))
            .collect();
        matches.sort_by_cached_key(|m| {
            (
                Reverse(m.score),
                normalize(&m.entry.title),
                m.entry.id.0.clone(),
            )
        });
        matches.truncate(limit);
        let entries: Vec<Entry> = matches.into_iter().map(|m| m.entry).collect();
        *self.offered() = entries
            .iter()
            .map(|e| (e.id.clone(), e.action.clone()))
            .collect();
        entries
    }

    /// Runs a result returned by the latest search.
    pub fn run(&self, id: &ResultId) -> Result<(), RunError> {
        let action = self
            .offered()
            .get(id)
            .cloned()
            .ok_or(RunError::UnknownResult)?;
        self.runner.run(&action).map_err(RunError::Failed)
    }

    fn offered(&self) -> MutexGuard<'_, HashMap<ResultId, Action>> {
        // The map is replaced as a whole, so it is consistent even after a panic.
        self.offered.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::EntryKind;

    struct Fixed(Vec<Match>);

    impl SearchSource for Fixed {
        fn search(&self, _query: &str) -> Vec<Match> {
            self.0.clone()
        }
    }

    #[derive(Clone, Default)]
    struct Recorder {
        ran: Arc<Mutex<Vec<Action>>>,
        fail_with: Option<String>,
    }

    impl ActionRunner for Recorder {
        fn run(&self, action: &Action) -> Result<(), String> {
            self.ran.lock().unwrap().push(action.clone());
            self.fail_with.clone().map_or(Ok(()), Err)
        }
    }

    fn found(title: &str, score: u32) -> Match {
        Match {
            entry: Entry {
                id: ResultId(title.to_lowercase()),
                title: title.into(),
                kind: EntryKind::Application,
                action: Action::LaunchApp {
                    app_id: title.into(),
                },
            },
            score: Score(score),
        }
    }

    fn launcher(matches: Vec<Match>, runner: Recorder) -> Launcher {
        Launcher::new(vec![Arc::new(Fixed(matches))], Box::new(runner))
    }

    fn titles(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.title.as_str()).collect()
    }

    #[test]
    fn merges_sources_ordered_by_score_then_title() {
        let launcher = Launcher::new(
            vec![
                Arc::new(Fixed(vec![found("Beta", 5), found("Low", 1)])),
                Arc::new(Fixed(vec![found("Alpha", 5), found("Top", 9)])),
            ],
            Box::new(Recorder::default()),
        );
        assert_eq!(
            titles(&launcher.search("x", 10)),
            ["Top", "Alpha", "Beta", "Low"]
        );
    }

    #[test]
    fn limits_the_number_of_results() {
        let launcher = launcher(vec![found("A", 1), found("B", 2)], Recorder::default());
        assert_eq!(titles(&launcher.search("x", 1)), ["B"]);
    }

    #[test]
    fn runs_the_action_of_an_offered_result() {
        let runner = Recorder::default();
        let launcher = launcher(vec![found("Paint", 1)], runner.clone());
        launcher.search("pa", 10);
        assert_eq!(launcher.run(&ResultId("paint".into())), Ok(()));
        assert_eq!(
            *runner.ran.lock().unwrap(),
            [Action::LaunchApp {
                app_id: "Paint".into()
            }]
        );
    }

    #[test]
    fn refuses_ids_that_were_not_offered() {
        let runner = Recorder::default();
        let launcher = launcher(vec![found("A", 1), found("B", 2)], runner.clone());
        launcher.search("x", 1);
        // "a" exists in the source but was cut off by the limit.
        assert_eq!(
            launcher.run(&ResultId("a".into())),
            Err(RunError::UnknownResult)
        );
        assert_eq!(
            launcher.run(&ResultId("cmd".into())),
            Err(RunError::UnknownResult)
        );
        assert!(runner.ran.lock().unwrap().is_empty());
    }

    #[test]
    fn explains_errors_with_catalog_messages() {
        assert_eq!(
            RunError::UnknownResult.message(),
            Message::new("error.unknownResult")
        );
        assert_eq!(
            RunError::Failed("5".into()).message(),
            Message::new("error.runFailed").with("reason", "5")
        );
    }

    #[test]
    fn reports_why_an_action_failed() {
        let runner = Recorder {
            fail_with: Some("access denied".into()),
            ..Recorder::default()
        };
        let launcher = launcher(vec![found("A", 1)], runner);
        launcher.search("a", 10);
        assert_eq!(
            launcher.run(&ResultId("a".into())),
            Err(RunError::Failed("access denied".into()))
        );
    }
}
