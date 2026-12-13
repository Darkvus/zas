//! `snip signature`: texts kept in `snippets.toml`, copied or pasted with their
//! placeholders filled in.

use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use super::{Match, SearchSource};
use crate::domain::{
    expand, match_score, Action, Entry, EntryKind, LocalTime, Message, ResultId, Score, Snippet,
};
use crate::infrastructure::SnippetSet;

const WORDS: [&str; 5] = ["snip", "snippet", "snippets", "fragmento", "fragmentos"];
/// A snippet found by its exact keyword is as good as a sum or a web search.
const BY_KEYWORD: u32 = 9500;
const LISTED: u32 = 9000;
const SUBTITLE_CHARS: usize = 80;

/// What the placeholders need from the machine: the clock and the clipboard.
pub trait SnippetContext: Send + Sync {
    fn now(&self) -> LocalTime;
    fn clipboard(&self) -> Option<String>;
}

pub struct SnippetSource {
    context: Arc<dyn SnippetContext>,
    /// Opened when the file has a problem, so the user can fix it.
    file: PathBuf,
    set: RwLock<SnippetSet>,
}

impl SnippetSource {
    pub fn new(context: Arc<dyn SnippetContext>, file: PathBuf) -> Self {
        Self {
            context,
            file,
            set: RwLock::new(SnippetSet::default()),
        }
    }

    /// Uses what the file holds now.
    pub fn replace(&self, set: SnippetSet) {
        *self
            .set
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = set;
    }

    fn entry(&self, snippet: &Snippet) -> Entry {
        // Read when the result is made, so the preview and the copy agree.
        let text = expand(&snippet.text, &self.context.now(), &|| {
            self.context.clipboard()
        });
        let first = text
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let shortened: String = first.chars().take(SUBTITLE_CHARS).collect();
        let more = if first.chars().count() > SUBTITLE_CHARS {
            "…"
        } else {
            ""
        };
        let mut entry = Entry::new(
            ResultId(format!("snippet:{}", snippet.keyword.to_lowercase())),
            snippet.name.clone(),
            EntryKind::Snippet,
            Action::Copy { text: text.clone() },
        );
        entry.subtitle = Some(format!("{} · {shortened}{more}", snippet.keyword));
        entry.badge = Some("¶".into());
        entry.alternatives = vec![Action::PasteText { text }];
        entry
    }

    fn problem(&self, set: &SnippetSet) -> Option<Match> {
        let reason = set.problems.first()?;
        let mut entry = Entry::new(
            ResultId("snippet:problem".into()),
            "snippet:problem".into(),
            EntryKind::Keyword,
            Action::OpenPath {
                path: self.file.to_string_lossy().into_owned(),
            },
        );
        entry.reason = Some(Message::new("snippet.problem"));
        entry.hint = Some(Message::new("snippet.problemHint").with("reason", reason));
        entry.badge = Some("⚠".into());
        Some(Match {
            entry,
            score: Score(BY_KEYWORD),
        })
    }
}

/// The first word of the query and the rest.
fn split(query: &str) -> (&str, &str) {
    let (word, rest) = query
        .trim_start()
        .split_once(char::is_whitespace)
        .unwrap_or((query.trim(), ""));
    (word, rest.trim())
}

impl SearchSource for SnippetSource {
    fn claims(&self, query: &str) -> bool {
        // A bare `snip` still lets `Snippets file` show among the commands.
        let (word, rest) = split(query);
        !rest.is_empty() && WORDS.iter().any(|w| w.eq_ignore_ascii_case(word))
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let set = self
            .set
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (word, rest) = split(query);
        if !WORDS.iter().any(|w| w.eq_ignore_ascii_case(word)) {
            // Only the whole keyword: a short one would otherwise be everywhere.
            return set
                .snippets
                .iter()
                .filter(|s| s.keyword.eq_ignore_ascii_case(query.trim()))
                .map(|s| Match {
                    entry: self.entry(s),
                    score: Score(BY_KEYWORD),
                })
                .collect();
        }
        let mut found: Vec<Match> = self.problem(&set).into_iter().collect();
        for (index, snippet) in set.snippets.iter().enumerate() {
            let score = if rest.is_empty() {
                Score(LISTED - u32::try_from(index).unwrap_or(0).min(LISTED - 1))
            } else {
                let by_name = match_score(rest, &snippet.name);
                let by_keyword = match_score(rest, &snippet.keyword);
                match by_name.max(by_keyword) {
                    Some(score) => Score(score.0 + 3000),
                    None => continue,
                }
            };
            found.push(Match {
                entry: self.entry(snippet),
                score,
            });
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::parse_snippets;

    struct Fixed;

    impl SnippetContext for Fixed {
        fn now(&self) -> LocalTime {
            LocalTime {
                year: 2026,
                month: 3,
                day: 7,
                hour: 9,
                minute: 5,
            }
        }
        fn clipboard(&self) -> Option<String> {
            Some("copied".into())
        }
    }

    fn source(file: &str) -> SnippetSource {
        let source = SnippetSource::new(Arc::new(Fixed), PathBuf::from("C:\\Zas\\snippets.toml"));
        source.replace(parse_snippets(file));
        source
    }

    const FILE: &str = r#"
[[snippets]]
keyword = "sig"
name = "Email signature"
text = "Regards,\nAna"

[[snippets]]
keyword = "today"
name = "Today"
text = "{date} {time}"

[[snippets]]
keyword = "quote"
name = "Quote"
text = "> {clipboard}"
"#;

    fn titles(found: &[Match]) -> Vec<&str> {
        found.iter().map(|m| m.entry.title.as_str()).collect()
    }

    #[test]
    fn snip_lists_every_snippet_in_the_order_of_the_file() {
        let found = source(FILE).search("snip");
        let mut sorted = found.clone();
        sorted.sort_by_key(|m| std::cmp::Reverse(m.score));
        assert_eq!(titles(&sorted), ["Email signature", "Today", "Quote"]);
        assert_eq!(titles(&source(FILE).search("Snippets  ")).len(), 3);
    }

    #[test]
    fn words_narrow_the_list_by_name_or_keyword() {
        let s = source(FILE);
        assert_eq!(titles(&s.search("snip sign")), ["Email signature"]);
        assert_eq!(titles(&s.search("snip quo")), ["Quote"]);
        assert_eq!(titles(&s.search("snip tod")), ["Today"]);
        assert!(s.search("snip zzz").is_empty());
    }

    #[test]
    fn only_snip_with_words_claims_the_query() {
        let s = source(FILE);
        assert!(s.claims("snip sig"));
        assert!(s.claims("SNIPPETS sig"));
        assert!(!s.claims("snip"));
        assert!(!s.claims("sig"));
        assert!(!s.claims("snipping tool"));
    }

    #[test]
    fn the_whole_keyword_finds_its_snippet() {
        let s = source(FILE);
        assert_eq!(titles(&s.search("today")), ["Today"]);
        assert_eq!(titles(&s.search(" SIG ")), ["Email signature"]);
        assert!(s.search("si").is_empty());
        assert!(s.search("sig now").is_empty());
    }

    #[test]
    fn the_text_is_expanded_and_can_be_pasted_instead() {
        let found = source(FILE).search("today");
        let entry = &found[0].entry;
        assert_eq!(entry.kind, EntryKind::Snippet);
        let text = "2026-03-07 09:05".to_owned();
        assert_eq!(entry.action, Action::Copy { text: text.clone() });
        assert_eq!(entry.alternatives, vec![Action::PasteText { text }]);
        let quote = source(FILE).search("quote");
        assert_eq!(
            quote[0].entry.action,
            Action::Copy {
                text: "> copied".into()
            }
        );
    }

    #[test]
    fn the_subtitle_shows_the_keyword_and_the_first_line() {
        let found = source(FILE).search("sig");
        assert_eq!(found[0].entry.subtitle.as_deref(), Some("sig · Regards,"));
    }

    #[test]
    fn a_file_with_a_problem_offers_to_open_it() {
        let s = source("[[snippets]]\nkeyword = \"a b\"\ntext = \"x\"\n");
        let found = s.search("snip");
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].entry.action,
            Action::OpenPath {
                path: "C:\\Zas\\snippets.toml".into()
            }
        );
        // Not while looking for something else.
        assert!(s.search("firefox").is_empty());
    }

    #[test]
    fn every_text_has_a_translation() {
        use crate::application::translate;
        use crate::domain::Locale;
        let s = source("[[snippets]]\nkeyword = \"a b\"\ntext = \"x\"\n");
        let entry = s.search("snip").remove(0).entry;
        for message in [entry.reason.unwrap(), entry.hint.unwrap()] {
            for locale in Locale::ALL {
                assert_ne!(translate(locale, &message), message.key, "{locale:?}");
            }
        }
    }
}
