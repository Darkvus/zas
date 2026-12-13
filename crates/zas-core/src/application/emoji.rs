//! `emoji <words>` or `:words`: emoji and symbols by name, in English and Spanish.
//! `Enter` copies, `Ctrl+Enter` pastes into the window that was in use.

use super::{Match, SearchSource};
use crate::domain::{
    parse_symbols, search_symbols, symbol_id, Action, Entry, EntryKind, ResultId, Score, Symbol,
};

const WORDS: [&str; 2] = ["emoji", "emojis"];
/// What the table holds, from the Unicode CLDR annotations.
const TABLE: &str = include_str!("../../data/emoji.tsv");
/// Above the other sources, which only ever see a query that is not claimed.
const LISTED: u32 = 9000;

pub struct EmojiSource {
    symbols: Vec<Symbol>,
}

impl EmojiSource {
    /// With the table that ships in the app.
    pub fn bundled() -> Self {
        Self::from_table(TABLE)
    }

    pub fn from_table(table: &str) -> Self {
        Self {
            symbols: parse_symbols(table),
        }
    }

    fn entry(&self, index: usize, spanish: bool) -> Entry {
        let symbol = &self.symbols[index];
        let (name, other) = if spanish {
            (&symbol.es_name, &symbol.en_name)
        } else {
            (&symbol.en_name, &symbol.es_name)
        };
        let mut entry = Entry::new(
            ResultId(format!("emoji:{}", symbol_id(&symbol.glyph))),
            name.clone(),
            EntryKind::Emoji,
            Action::Copy {
                text: symbol.glyph.clone(),
            },
        );
        if other != name {
            entry.subtitle = Some(other.clone());
        }
        entry.badge = Some(symbol.glyph.clone());
        entry.alternatives = vec![Action::PasteText {
            text: symbol.glyph.clone(),
        }];
        entry
    }
}

/// The words to look for, when the query asks for emoji.
fn asked(query: &str) -> Option<&str> {
    let query = query.trim_start();
    if let Some(rest) = query.strip_prefix(':') {
        return (!rest.starts_with(char::is_whitespace)).then_some(rest.trim());
    }
    let (word, rest) = query
        .split_once(char::is_whitespace)
        .unwrap_or((query.trim(), ""));
    WORDS
        .iter()
        .any(|w| w.eq_ignore_ascii_case(word))
        .then_some(rest.trim())
}

impl SearchSource for EmojiSource {
    fn claims(&self, query: &str) -> bool {
        asked(query).is_some_and(|words| !words.is_empty())
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some(words) = asked(query) else {
            return Vec::new();
        };
        if words.is_empty() {
            // A bare `emoji` offers the first ones of the table: the faces.
            return (0..self.symbols.len().min(20))
                .map(|index| Match {
                    entry: self.entry(index, false),
                    score: Score(LISTED - u32::try_from(index).unwrap_or(0)),
                })
                .collect();
        }
        search_symbols(&self.symbols, words)
            .into_iter()
            .map(|hit| Match {
                entry: self.entry(hit.index, hit.spanish),
                score: Score(hit.score),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "\
😀\tgrinning face\tsmile\tcara sonriendo\tsonrisa\n\
❤️\tred heart\tlove\tcorazón rojo\tamor\n\
€\teuro\tcurrency\teuro\tmoneda\n";

    fn source() -> EmojiSource {
        EmojiSource::from_table(TABLE)
    }

    #[test]
    fn emoji_and_the_colon_claim_a_query_with_words() {
        let s = source();
        assert!(s.claims("emoji heart"));
        assert!(s.claims("  EMOJIS heart"));
        assert!(s.claims(":heart"));
        assert!(s.claims(":red heart"));
        assert!(!s.claims("emoji"));
        assert!(!s.claims(":"));
        assert!(!s.claims(": heart"));
        assert!(!s.claims("emojiheart"));
        assert!(!s.claims("heart"));
    }

    #[test]
    fn both_forms_list_the_same_results() {
        let s = source();
        let titles =
            |q: &str| -> Vec<String> { s.search(q).into_iter().map(|m| m.entry.title).collect() };
        assert_eq!(titles("emoji heart"), ["red heart"]);
        assert_eq!(titles(":heart"), ["red heart"]);
        assert!(s.search("heart").is_empty());
    }

    #[test]
    fn enter_copies_and_ctrl_enter_pastes_the_glyph() {
        let found = source().search(":euro");
        let entry = &found[0].entry;
        assert_eq!(entry.kind, EntryKind::Emoji);
        assert_eq!(entry.action, Action::Copy { text: "€".into() });
        assert_eq!(
            entry.alternatives,
            vec![Action::PasteText { text: "€".into() }]
        );
        assert_eq!(entry.badge.as_deref(), Some("€"));
        assert_eq!(entry.id, ResultId("emoji:20ac".into()));
        // Same name in both languages: no second line.
        assert_eq!(entry.subtitle, None);
    }

    #[test]
    fn the_title_is_in_the_language_of_the_query() {
        let s = source();
        let en = s.search(":heart").remove(0).entry;
        assert_eq!(en.title, "red heart");
        assert_eq!(en.subtitle.as_deref(), Some("corazón rojo"));
        let es = s.search(":corazon").remove(0).entry;
        assert_eq!(es.title, "corazón rojo");
        assert_eq!(es.subtitle.as_deref(), Some("red heart"));
    }

    #[test]
    fn a_bare_emoji_offers_some_to_start_with() {
        assert_eq!(source().search("emoji").len(), 3);
        assert!(source().search("firefox").is_empty());
    }

    #[test]
    fn using_one_moves_it_up() {
        use crate::application::{Launcher, Usage};
        use std::sync::Arc;
        struct Nothing;
        impl crate::application::ActionRunner for Nothing {
            fn run(&self, _: &Action) -> Result<(), String> {
                Ok(())
            }
        }
        let table = "💔\tbroken heart\tx\tcorazón roto\tx\n❤️\tred heart\tx\tcorazón rojo\tx\n";
        let launcher = Launcher::new(
            vec![Arc::new(EmojiSource::from_table(table))],
            Box::new(Nothing),
        )
        .with_usage(Arc::new(Usage::in_memory()));
        let first = launcher.search("emoji heart", 5);
        assert_eq!(first.len(), 2);
        let last = first[1].id.clone();
        launcher.run(&last, 0).unwrap();
        assert_eq!(launcher.search("emoji heart", 5)[0].id, last);
    }

    #[test]
    fn the_bundled_table_answers() {
        let s = EmojiSource::bundled();
        assert!(s.search(":sonrisa").len() > 1);
        assert!(s.claims("emoji arrow"));
    }
}
