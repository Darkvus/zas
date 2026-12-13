//! `?`, `help` or `ayuda`: the pages of the wiki, one result each. `Enter` opens the
//! page in the browser; the first result is the start page.

use super::{translate, Match, SearchSource};
use crate::domain::{
    match_score, Action, Entry, EntryKind, Locale, Message, ResultId, Score, HELP_TOPICS,
};

const WORDS: [&str; 2] = ["help", "ayuda"];
const LISTED: u32 = 9000;

pub struct HelpSource;

/// The words after the keyword, when the query asks for help.
fn asked(query: &str) -> Option<&str> {
    let query = query.trim();
    if let Some(rest) = query.strip_prefix('?') {
        return Some(rest.trim());
    }
    let (word, rest) = query.split_once(char::is_whitespace).unwrap_or((query, ""));
    WORDS
        .iter()
        .any(|w| w.eq_ignore_ascii_case(word))
        .then_some(rest.trim())
}

impl SearchSource for HelpSource {
    fn claims(&self, query: &str) -> bool {
        asked(query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some(words) = asked(query) else {
            return Vec::new();
        };
        HELP_TOPICS
            .iter()
            .enumerate()
            .filter_map(|(index, topic)| {
                let score = if words.is_empty() {
                    LISTED - u32::try_from(index).unwrap_or(0)
                } else {
                    // The name in either language, so that `help puertos` works too.
                    let title = |locale| translate(locale, &Message::new(topic.title));
                    let best = Locale::ALL
                        .into_iter()
                        .filter_map(|locale| match_score(words, &title(locale)))
                        .max()?;
                    best.0 + 3000
                };
                let mut entry = Entry::new(
                    ResultId(format!("help:{}", topic.id)),
                    topic.title.into(),
                    EntryKind::Help,
                    Action::OpenHelp {
                        topic: topic.id.into(),
                    },
                );
                entry.reason = Some(Message::new(topic.title));
                entry.hint = Some(Message::new("help.hint"));
                entry.badge = Some("?".into());
                Some(Match {
                    entry,
                    score: Score(score),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(query: &str) -> Vec<String> {
        let mut found = HelpSource.search(query);
        found.sort_by_key(|m| std::cmp::Reverse(m.score));
        found.into_iter().map(|m| m.entry.id.0).collect()
    }

    #[test]
    fn the_three_words_ask_for_help() {
        for query in [
            "?",
            "help",
            "ayuda",
            " HELP ",
            "Ayuda",
            "? ",
            "?ports",
            "help ports",
        ] {
            assert!(HelpSource.claims(query), "{query:?}");
        }
        for query in ["helpful", "ayudas", "firefox", "", "a ?", "helper ports"] {
            assert!(!HelpSource.claims(query), "{query:?}");
            assert!(HelpSource.search(query).is_empty(), "{query:?}");
        }
    }

    #[test]
    fn the_list_starts_with_zas_help_and_has_a_result_per_topic() {
        let all = ids("?");
        assert_eq!(all.len(), HELP_TOPICS.len());
        assert_eq!(all[0], "help:home");
        assert_eq!(ids("help"), all);
        assert_eq!(ids("ayuda"), all);
        let first = &HelpSource.search("?")[0].entry;
        assert_eq!(first.kind, EntryKind::Help);
        assert_eq!(
            first.action,
            Action::OpenHelp {
                topic: "home".into()
            }
        );
    }

    #[test]
    fn words_narrow_the_topics_in_either_language() {
        assert_eq!(ids("help ports")[0], "help:ports");
        assert_eq!(ids("?puertos")[0], "help:ports");
        assert_eq!(ids("ayuda atajos")[0], "help:shortcuts");
        assert!(ids("help zzzz").is_empty());
    }

    #[test]
    fn every_topic_is_named_in_both_languages() {
        for found in HelpSource.search("?") {
            let entry = found.entry;
            for message in [entry.reason.unwrap(), entry.hint.unwrap()] {
                for locale in Locale::ALL {
                    assert_ne!(translate(locale, &message), message.key, "{locale:?}");
                }
            }
        }
    }
}
