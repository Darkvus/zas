use std::cmp::Reverse;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::Usage;
use crate::domain::{normalize, Action, Entry, EntryKind, Message, ResultId, Score};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub entry: Entry,
    pub score: Score,
}

/// A provider of results. Adding a source does not change the search use case.
pub trait SearchSource: Send + Sync {
    fn search(&self, query: &str) -> Vec<Match>;

    /// Whether this query is meant for this source alone, as when it starts with
    /// the keyword of a command. Then no other source is asked.
    fn claims(&self, _query: &str) -> bool {
        false
    }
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

/// What running a result leaves to do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// The launcher has something more to show, such as the output of a command.
    pub keep_open: bool,
    /// Text for the search box, when the result was a suggestion to type.
    pub complete: Option<String>,
    /// Something to tell the user before the launcher closes, for an action that
    /// leaves nothing to see, such as copying.
    pub notice: Option<Message>,
}

pub struct Launcher {
    sources: Vec<Arc<dyn SearchSource>>,
    runner: Box<dyn ActionRunner>,
    usage: Arc<Usage>,
    /// The action of each result, then its alternatives.
    offered: Mutex<HashMap<ResultId, (EntryKind, Vec<Action>)>>,
    /// Counts searches, so that a slow one cannot replace the answer to a newer one.
    latest: AtomicU64,
}

impl Launcher {
    pub fn new(sources: Vec<Arc<dyn SearchSource>>, runner: Box<dyn ActionRunner>) -> Self {
        Self {
            sources,
            runner,
            usage: Arc::new(Usage::in_memory()),
            offered: Mutex::new(HashMap::new()),
            latest: AtomicU64::new(0),
        }
    }

    /// Ranks by what the user picks often, and remembers it in `usage`.
    pub fn with_usage(mut self, usage: Arc<Usage>) -> Self {
        self.usage = usage;
        self
    }

    /// Best results first, at most `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Entry> {
        let ticket = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        let claiming: Vec<_> = self
            .sources
            .iter()
            .filter(|source| source.claims(query))
            .collect();
        let asked: Vec<_> = if claiming.is_empty() {
            self.sources.iter().collect()
        } else {
            claiming
        };
        let mut matches: Vec<Match> = asked
            .into_iter()
            .flat_map(|source| source.search(query))
            .collect();
        matches.sort_by_cached_key(|m| {
            (
                Reverse(m.score.0 + self.usage.boost(&m.entry.id.0)),
                normalize(&m.entry.title),
                m.entry.id.0.clone(),
            )
        });
        matches.truncate(limit);
        let entries: Vec<Entry> = matches.into_iter().map(|m| m.entry).collect();
        let mut offered = self.offered();
        // What is on screen belongs to the newest search, however long it takes.
        if self.latest.load(Ordering::SeqCst) == ticket {
            *offered = entries
                .iter()
                .map(|e| {
                    let actions = std::iter::once(e.action.clone())
                        .chain(e.alternatives.iter().cloned())
                        .collect();
                    (e.id.clone(), (e.kind, actions))
                })
                .collect();
        }
        entries
    }

    /// Runs a result returned by the latest search. `choice` 0 is its own action;
    /// 1 and up are its alternatives, which a result without that many does not have.
    pub fn run(&self, id: &ResultId, choice: usize) -> Result<Ran, RunError> {
        let action = self
            .offered()
            .get(id)
            .and_then(|(_, actions)| actions.get(choice))
            .cloned()
            .ok_or(RunError::UnknownResult)?;
        // Typing a suggestion changes only the search box, not the host.
        if let Action::Complete { text } = &action {
            return Ok(Ran {
                keep_open: true,
                complete: Some(text.clone()),
                ..Ran::default()
            });
        }
        self.runner.run(&action).map_err(RunError::Failed)?;
        // The sum is different every time; the others are worth remembering.
        if id.0 != "calc" {
            self.usage.record(&id.0);
        }
        // A copy leaves nothing on screen, so the launcher says it was done.
        let notice = matches!(action, Action::Copy { .. }).then(|| Message::new("notice.copied"));
        Ok(Ran {
            keep_open: action.keeps_window_open() || notice.is_some(),
            notice,
            ..Ran::default()
        })
    }

    /// The kind and the own action of a result returned by the latest search, for
    /// what looks at a result without running it, such as the preview.
    pub fn target(&self, id: &ResultId) -> Option<(EntryKind, Action)> {
        let offered = self.offered();
        let (kind, actions) = offered.get(id)?;
        Some((*kind, actions.first()?.clone()))
    }

    fn offered(&self) -> MutexGuard<'_, HashMap<ResultId, (EntryKind, Vec<Action>)>> {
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
            entry: Entry::new(
                ResultId(title.to_lowercase()),
                title.into(),
                EntryKind::Application,
                Action::LaunchApp {
                    app_id: title.into(),
                },
            ),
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
    fn a_result_of_the_latest_search_can_be_looked_at_without_running_it() {
        let runner = Recorder::default();
        let launcher = launcher(vec![found("Paint", 1)], runner.clone());
        assert_eq!(launcher.target(&ResultId("paint".into())), None);
        launcher.search("pa", 10);
        assert_eq!(
            launcher.target(&ResultId("paint".into())),
            Some((
                EntryKind::Application,
                Action::LaunchApp {
                    app_id: "Paint".into()
                }
            ))
        );
        assert_eq!(launcher.target(&ResultId("other".into())), None);
        assert!(runner.ran.lock().unwrap().is_empty());
    }

    #[test]
    fn runs_the_action_of_an_offered_result() {
        let runner = Recorder::default();
        let launcher = launcher(vec![found("Paint", 1)], runner.clone());
        launcher.search("pa", 10);
        assert_eq!(
            launcher.run(&ResultId("paint".into()), 0),
            Ok(Ran {
                keep_open: false,
                ..Ran::default()
            })
        );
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
            launcher.run(&ResultId("a".into()), 0),
            Err(RunError::UnknownResult)
        );
        assert_eq!(
            launcher.run(&ResultId("cmd".into()), 0),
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

    /// Answers "slow" only when released, and anything else at once.
    struct Gated {
        release: Mutex<std::sync::mpsc::Receiver<()>>,
        started: std::sync::mpsc::Sender<()>,
    }

    impl SearchSource for Gated {
        fn search(&self, query: &str) -> Vec<Match> {
            if query == "slow" {
                self.started.send(()).unwrap();
                self.release.lock().unwrap().recv().unwrap();
                vec![found("Slow", 1)]
            } else {
                vec![found("Fast", 1)]
            }
        }
    }

    #[test]
    fn a_slow_search_cannot_replace_a_newer_answer() {
        let (release, wait) = std::sync::mpsc::channel();
        let (started, is_running) = std::sync::mpsc::channel();
        let runner = Recorder::default();
        let launcher = Arc::new(Launcher::new(
            vec![Arc::new(Gated {
                release: Mutex::new(wait),
                started,
            })],
            Box::new(runner.clone()),
        ));
        let slow = {
            let launcher = Arc::clone(&launcher);
            std::thread::spawn(move || launcher.search("slow", 10))
        };
        is_running.recv().unwrap();
        assert_eq!(titles(&launcher.search("fast", 10)), ["Fast"]);
        release.send(()).unwrap();
        // It still answers its own caller...
        assert_eq!(titles(&slow.join().unwrap()), ["Slow"]);
        // ...but only the newer result can be run.
        assert_eq!(
            launcher.run(&ResultId("slow".into()), 0),
            Err(RunError::UnknownResult)
        );
        assert_eq!(
            launcher.run(&ResultId("fast".into()), 0),
            Ok(Ran {
                keep_open: false,
                ..Ran::default()
            })
        );
        assert_eq!(runner.ran.lock().unwrap().len(), 1);
    }

    struct Claiming(bool);

    impl SearchSource for Claiming {
        fn search(&self, _query: &str) -> Vec<Match> {
            vec![found("Mine", 1)]
        }

        fn claims(&self, _query: &str) -> bool {
            self.0
        }
    }

    #[test]
    fn a_source_that_claims_the_query_is_the_only_one_asked() {
        let others = || Arc::new(Fixed(vec![found("Other", 9)])) as Arc<dyn SearchSource>;
        let claiming = Launcher::new(
            vec![others(), Arc::new(Claiming(true))],
            Box::new(Recorder::default()),
        );
        assert_eq!(titles(&claiming.search("x", 10)), ["Mine"]);
        let idle = Launcher::new(
            vec![others(), Arc::new(Claiming(false))],
            Box::new(Recorder::default()),
        );
        assert_eq!(titles(&idle.search("x", 10)), ["Other", "Mine"]);
    }

    #[test]
    fn says_when_the_launcher_has_more_to_show() {
        let command = |show_output| Match {
            entry: Entry::new(
                ResultId(format!("run-{show_output}")),
                "Run".into(),
                EntryKind::Script,
                Action::RunScript {
                    command: "c".into(),
                    argument: String::new(),
                    show_output,
                },
            ),
            score: Score(1),
        };
        let launcher = launcher(vec![command(true), command(false)], Recorder::default());
        launcher.search("x", 10);
        assert_eq!(
            launcher.run(&ResultId("run-true".into()), 0),
            Ok(Ran {
                keep_open: true,
                ..Ran::default()
            })
        );
        assert_eq!(
            launcher.run(&ResultId("run-false".into()), 0),
            Ok(Ran {
                keep_open: false,
                ..Ran::default()
            })
        );
    }

    #[test]
    fn a_suggestion_only_fills_the_search_box() {
        let suggestion = Match {
            entry: Entry::new(
                ResultId("keyword:pr".into()),
                "Pull requests".into(),
                EntryKind::Keyword,
                Action::Complete { text: "pr ".into() },
            ),
            score: Score(1),
        };
        let runner = Recorder::default();
        let launcher = launcher(vec![suggestion], runner.clone());
        launcher.search("p", 10);
        assert_eq!(
            launcher.run(&ResultId("keyword:pr".into()), 0),
            Ok(Ran {
                keep_open: true,
                complete: Some("pr ".into()),
                ..Ran::default()
            })
        );
        // Nothing was asked of the host.
        assert!(runner.ran.lock().unwrap().is_empty());
    }

    #[test]
    fn a_copy_says_so_before_the_launcher_closes() {
        let copy = Match {
            entry: Entry::new(
                ResultId("copy".into()),
                "Copy".into(),
                EntryKind::Script,
                Action::Copy { text: "hi".into() },
            ),
            score: Score(1),
        };
        let launcher = launcher(vec![copy], Recorder::default());
        launcher.search("x", 10);
        let ran = launcher.run(&ResultId("copy".into()), 0).unwrap();
        assert!(ran.keep_open);
        assert_eq!(ran.notice, Some(Message::new("notice.copied")));
        assert_eq!(ran.complete, None);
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
            launcher.run(&ResultId("a".into()), 0),
            Err(RunError::Failed("access denied".into()))
        );
    }

    #[test]
    fn an_alternative_runs_instead_of_the_main_action() {
        let runner = Recorder::default();
        let mut found = found("Zas", 5);
        found.entry.alternatives = vec![Action::Copy { text: "alt".into() }];
        let launcher = launcher(vec![found], runner.clone());
        launcher.search("zas", 5);
        launcher.run(&ResultId("zas".into()), 1).unwrap();
        assert_eq!(
            runner.ran.lock().unwrap().as_slice(),
            [Action::Copy { text: "alt".into() }]
        );
        assert_eq!(
            launcher.run(&ResultId("zas".into()), 2),
            Err(RunError::UnknownResult)
        );
    }
}
