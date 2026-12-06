//! `clip report`: what was copied lately, kept in memory only.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};

use super::{Match, SearchSource};
use crate::domain::{Action, Entry, EntryKind, Message, ResultId, Score};

const WORDS: [&str; 4] = ["clip", "clipboard", "portapapeles", "copiado"];
const CLEAR_WORDS: [&str; 4] = ["clear", "borrar", "limpiar", "vaciar"];
/// How many copies are remembered.
const LIMIT: usize = 50;
/// Longer texts are not remembered: they are files or logs, not something to paste again.
const MAX_CHARS: usize = 20_000;
const SHOWN: usize = 10;
const TITLE_CHARS: usize = 90;

/// The last things copied. It lives in memory: nothing is written to disk and it
/// is gone when Zas quits.
#[derive(Default)]
pub struct ClipboardHistory {
    items: Mutex<Vec<String>>,
}

impl ClipboardHistory {
    /// Remembers a copy. A text that is already there moves to the top.
    pub fn push(&self, text: &str) {
        if text.trim().is_empty() || text.chars().count() > MAX_CHARS {
            return;
        }
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.retain(|item| item != text);
        items.insert(0, text.to_owned());
        items.truncate(LIMIT);
    }

    pub fn clear(&self) {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// Newest first.
    pub fn recent(&self) -> Vec<String> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

pub struct ClipboardSource {
    history: Arc<ClipboardHistory>,
}

impl ClipboardSource {
    pub fn new(history: Arc<ClipboardHistory>) -> Self {
        Self { history }
    }
}

/// The text after the keyword, when the query starts with one.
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

/// The first line that says something, shortened.
fn title_of(text: &str) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() > TITLE_CHARS {
        let cut: String = line.chars().take(TITLE_CHARS).collect();
        format!("{cut}…")
    } else {
        line
    }
}

fn id_of(text: &str) -> ResultId {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    ResultId(format!("clip:{:x}", hasher.finish()))
}

fn clear_entry(score: u32) -> Match {
    let mut entry = Entry::new(
        ResultId("clip:clear".into()),
        "clip:clear".into(),
        EntryKind::Keyword,
        Action::ClearClipboardHistory,
    );
    entry.reason = Some(Message::new("clip.clear"));
    entry.hint = Some(Message::new("clip.clearHint"));
    entry.badge = Some("🗑".into());
    Match {
        entry,
        score: Score(score),
    }
}

fn search_in(history: &ClipboardHistory, query: &str) -> Vec<Match> {
    let Some(rest) = wanted(query) else {
        return Vec::new();
    };
    let lowered = rest.to_lowercase();
    if !lowered.is_empty() && CLEAR_WORDS.iter().any(|w| w.starts_with(&lowered)) {
        return vec![clear_entry(9000)];
    }
    let mut found: Vec<Match> = history
        .recent()
        .into_iter()
        .filter(|text| lowered.is_empty() || text.to_lowercase().contains(&lowered))
        .take(SHOWN)
        .enumerate()
        .map(|(rank, text)| {
            let mut entry = Entry::new(
                id_of(&text),
                title_of(&text),
                EntryKind::Clip,
                Action::Copy { text: text.clone() },
            );
            entry.hint = Some(Message::new("clip.size").with("chars", text.chars().count()));
            entry.badge = Some("⧉".into());
            Match {
                entry,
                score: Score(9000 - u32::try_from(rank).unwrap_or(0)),
            }
        })
        .collect();
    if lowered.is_empty() && !found.is_empty() {
        found.push(clear_entry(100));
    }
    found
}

impl SearchSource for ClipboardSource {
    fn claims(&self, query: &str) -> bool {
        wanted(query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        search_in(&self.history, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history(texts: &[&str]) -> Arc<ClipboardHistory> {
        let h = Arc::new(ClipboardHistory::default());
        for t in texts {
            h.push(t);
        }
        h
    }

    #[test]
    fn newest_first_and_a_repeat_moves_up() {
        let h = history(&["a", "b", "c", "a"]);
        assert_eq!(h.recent(), ["a", "c", "b"]);
    }

    #[test]
    fn blanks_and_huge_texts_are_not_kept() {
        let h = history(&["", "   \n", &"x".repeat(MAX_CHARS + 1)]);
        assert!(h.recent().is_empty());
    }

    #[test]
    fn keeps_a_limited_number() {
        let h = ClipboardHistory::default();
        for n in 0..LIMIT + 10 {
            h.push(&n.to_string());
        }
        assert_eq!(h.recent().len(), LIMIT);
        assert_eq!(h.recent()[0], (LIMIT + 9).to_string());
    }

    #[test]
    fn only_the_keyword_claims_the_query() {
        let h = history(&[]);
        let s = ClipboardSource::new(Arc::clone(&h));
        assert!(s.claims("clip"));
        assert!(s.claims("Clipboard foo"));
        assert!(s.claims("portapapeles"));
        assert!(!s.claims("clipper"));
    }

    #[test]
    fn lists_recent_copies_and_filters_them() {
        let h = history(&["first line\nsecond", "https://example.com", "Hello World"]);
        let s = ClipboardSource::new(Arc::clone(&h));
        let all = s.search("clip");
        assert_eq!(all.len(), 4, "three copies and the way to clear them");
        assert_eq!(all[0].entry.title, "Hello World");
        assert_eq!(
            all[0].entry.action,
            Action::Copy {
                text: "Hello World".into()
            }
        );
        assert_eq!(all[2].entry.title, "first line");
        let found = s.search("clip WORLD");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.title, "Hello World");
    }

    #[test]
    fn clearing_is_one_result_of_its_own() {
        let h = history(&["secret"]);
        let found = ClipboardSource::new(Arc::clone(&h)).search("clip cle");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.action, Action::ClearClipboardHistory);
        assert_eq!(
            ClipboardSource::new(Arc::clone(&h))
                .search("clip borr")
                .len(),
            1
        );
    }

    #[test]
    fn long_titles_are_cut() {
        let h = history(&[&"word ".repeat(100)]);
        let title = ClipboardSource::new(Arc::clone(&h)).search("clip")[0]
            .entry
            .title
            .clone();
        assert_eq!(title.chars().count(), TITLE_CHARS + 1);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn an_empty_history_offers_nothing_to_clear() {
        let h = history(&[]);
        assert!(ClipboardSource::new(Arc::clone(&h))
            .search("clip")
            .is_empty());
    }
}
