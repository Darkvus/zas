//! `win chrome`: brings one of the open windows to the front.

use std::sync::Arc;

use super::{Match, SearchSource};
use crate::domain::{match_score, Action, Entry, EntryKind, ResultId, Score};

const WORDS: [&str; 3] = ["win", "window", "ventana"];
const MAX_RESULTS: usize = 10;

/// A window that is open on the desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindow {
    /// The handle Windows gave it. Only meaningful while the window lives.
    pub handle: i64,
    pub title: String,
}

/// Where the open windows come from.
pub trait WindowList: Send + Sync {
    fn windows(&self) -> Vec<OpenWindow>;
}

pub struct WindowSource {
    list: Arc<dyn WindowList>,
}

impl WindowSource {
    pub fn new(list: Arc<dyn WindowList>) -> Self {
        Self { list }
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

impl SearchSource for WindowSource {
    fn claims(&self, query: &str) -> bool {
        // A bare `win` is also the start of "Windows Security": do not hide those.
        wanted(query).is_some_and(|rest| !rest.is_empty())
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some(text) = wanted(query) else {
            return Vec::new();
        };
        let mut found: Vec<(Score, OpenWindow)> = self
            .list
            .windows()
            .into_iter()
            .filter_map(|w| {
                let score = if text.is_empty() {
                    Score(0)
                } else {
                    match_score(text, &w.title)?
                };
                Some((score, w))
            })
            .collect();
        // Stable: windows with the same score keep the order of the desktop.
        found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        found
            .into_iter()
            .take(MAX_RESULTS)
            .enumerate()
            .map(|(rank, (_, window))| {
                let mut entry = Entry::new(
                    ResultId(format!("window:{}", window.handle)),
                    window.title,
                    EntryKind::Window,
                    Action::FocusWindow {
                        handle: window.handle,
                    },
                );
                entry.badge = Some("▭".into());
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

    struct Fixed(Vec<OpenWindow>);
    impl WindowList for Fixed {
        fn windows(&self) -> Vec<OpenWindow> {
            self.0.clone()
        }
    }

    fn source() -> WindowSource {
        let w = |handle, title: &str| OpenWindow {
            handle,
            title: title.into(),
        };
        WindowSource::new(Arc::new(Fixed(vec![
            w(1, "Inbox - Mail"),
            w(2, "zas - Visual Studio Code"),
            w(3, "Docs - Google Chrome"),
        ])))
    }

    #[test]
    fn lists_every_window_for_the_bare_keyword() {
        let found = source().search("win");
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].entry.title, "Inbox - Mail");
        assert!(found[0].score > found[1].score);
    }

    #[test]
    fn filters_by_title() {
        let found = source().search("ventana chrome");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.action, Action::FocusWindow { handle: 3 });
    }

    #[test]
    fn only_claims_with_something_to_look_for() {
        let s = source();
        assert!(!s.claims("win"));
        assert!(s.claims("win code"));
        assert!(!s.claims("windows security"));
        assert!(s.search("firefox").is_empty());
        assert!(s.search("windows security").is_empty());
    }
}
