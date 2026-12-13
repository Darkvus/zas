//! Emoji and symbols found by their names, in English and Spanish.

use super::{match_score, normalize};

/// One emoji or symbol and what people call it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub glyph: String,
    pub en_name: String,
    pub es_name: String,
    /// The other words that find it, lower-cased and without accents.
    en_words: Vec<String>,
    es_words: Vec<String>,
}

/// A symbol that matched, and the language of the name that matched best.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub index: usize,
    pub score: u32,
    pub spanish: bool,
}

/// What a name match adds, so that it always ranks above a keyword match.
const BY_NAME: u32 = 2000;
const BY_WORD: u32 = 1000;
const EVERY_WORD_WHOLE: u32 = 500;

fn words_of(list: &str) -> Vec<String> {
    list.split('|')
        .flat_map(|keyword| {
            normalize(keyword)
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Reads the bundled table: one symbol per line, with its glyph, English name,
/// English words, Spanish name and Spanish words separated by tabs. Lines that
/// start with `#`, and lines that are not complete, are skipped.
pub fn parse_symbols(text: &str) -> Vec<Symbol> {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let glyph = fields.next().filter(|g| !g.is_empty())?;
            let en_name = fields.next()?;
            let en_words = fields.next()?;
            let es_name = fields.next()?;
            let es_words = fields.next()?;
            Some(Symbol {
                glyph: glyph.into(),
                en_name: en_name.into(),
                es_name: es_name.into(),
                en_words: words_of(en_words),
                es_words: words_of(es_words),
            })
        })
        .collect()
}

/// A stable name for a symbol, from its code points: `2764-fe0f`.
pub fn symbol_id(glyph: &str) -> String {
    glyph
        .chars()
        .map(|c| format!("{:x}", u32::from(c)))
        .collect::<Vec<_>>()
        .join("-")
}

fn side(query: &str, terms: &[&str], name: &str, words: &[String]) -> Option<u32> {
    if let Some(score) = match_score(query, name) {
        return Some(BY_NAME + score.0);
    }
    let name_words = words_of(name);
    let found = |term: &str| name_words.iter().chain(words).any(|w| w.starts_with(term));
    if terms.iter().all(|t| found(t)) {
        let whole = terms
            .iter()
            .all(|t| name_words.iter().chain(words).any(|w| w == t));
        Some(BY_WORD + if whole { EVERY_WORD_WHOLE } else { 0 })
    } else {
        None
    }
}

/// The symbols whose name or words match every word of `query`, best first;
/// equal scores keep the order of the table.
pub fn search_symbols(symbols: &[Symbol], query: &str) -> Vec<Hit> {
    let normalized = normalize(query);
    let terms: Vec<&str> = normalized.split_whitespace().collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = symbols
        .iter()
        .enumerate()
        .filter_map(|(index, s)| {
            let en = side(query, &terms, &s.en_name, &s.en_words);
            let es = side(query, &terms, &s.es_name, &s.es_words);
            let (score, spanish) = match (en, es) {
                (Some(en), Some(es)) if es > en => (es, true),
                (Some(en), _) => (en, false),
                (None, Some(es)) => (es, true),
                (None, None) => return None,
            };
            Some(Hit {
                index,
                score,
                spanish,
            })
        })
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.score));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "# comment\n\
😀\tgrinning face\tcheerful|smile|happy\tcara sonriendo\talegre|sonrisa\n\
❤️\tred heart\tlove|emotion\tcorazón rojo\tamor|emoción\n\
💔\tbroken heart\tbreakup\tcorazón roto\truptura|desamor\n\
→\tright-pointing arrow\tarrow|right\tflecha hacia la derecha\tflecha\n\
€\teuro\tcurrency|EUR\teuro\tmoneda|divisa\n\
bad line\n";

    fn names(query: &str) -> Vec<String> {
        let symbols = parse_symbols(TABLE);
        search_symbols(&symbols, query)
            .into_iter()
            .map(|h| symbols[h.index].en_name.clone())
            .collect()
    }

    #[test]
    fn the_table_skips_comments_and_incomplete_lines() {
        let symbols = parse_symbols(TABLE);
        assert_eq!(symbols.len(), 5);
        assert_eq!(symbols[1].glyph, "❤️");
        assert_eq!(symbols[1].es_name, "corazón rojo");
    }

    #[test]
    fn it_finds_by_the_english_name_or_a_word() {
        assert_eq!(names("grinning"), ["grinning face"]);
        assert_eq!(names("smile"), ["grinning face"]);
        assert_eq!(names("EUR"), ["euro"]);
    }

    #[test]
    fn it_finds_by_the_spanish_name_ignoring_accents() {
        assert_eq!(names("corazon rojo"), ["red heart"]);
        assert_eq!(names("sonrisa"), ["grinning face"]);
        assert_eq!(names("emocion"), ["red heart"]);
    }

    #[test]
    fn every_word_must_match() {
        assert_eq!(names("heart"), ["red heart", "broken heart"]);
        assert_eq!(names("heart love"), ["red heart"]);
        assert!(names("heart zzz").is_empty());
        assert!(names("   ").is_empty());
    }

    #[test]
    fn a_name_ranks_above_a_word_and_a_whole_name_above_a_part() {
        assert_eq!(names("arrow"), ["right-pointing arrow"]);
        let symbols = parse_symbols(TABLE);
        let hits = search_symbols(&symbols, "euro");
        assert_eq!(symbols[hits[0].index].en_name, "euro");
        // `love` is only a word of the heart; `broken` is part of a name.
        let love = search_symbols(&symbols, "love")[0];
        let broken = search_symbols(&symbols, "broken")[0];
        assert!(broken.score > love.score);
    }

    #[test]
    fn the_hit_says_which_language_matched() {
        let symbols = parse_symbols(TABLE);
        assert!(search_symbols(&symbols, "corazón")[0].spanish);
        assert!(!search_symbols(&symbols, "heart")[0].spanish);
    }

    #[test]
    fn the_id_is_made_of_code_points() {
        assert_eq!(symbol_id("❤️"), "2764-fe0f");
        assert_eq!(symbol_id("€"), "20ac");
    }

    #[test]
    fn the_bundled_table_is_usable() {
        let symbols = parse_symbols(include_str!("../../data/emoji.tsv"));
        assert!(symbols.len() > 1500);
        for glyph in ["😀", "→", "€", "™", "©", "—", "…", "⌘", "⌥", "⇧"] {
            assert!(
                symbols
                    .iter()
                    .any(|s| s.glyph.replace('\u{fe0f}', "") == glyph),
                "{glyph}"
            );
        }
        let found = |q: &str| search_symbols(&symbols, q).len();
        assert!(found("corazón") > 3 && found("heart") > 3);
        assert!(found("flecha") > 3 && found("arrow") > 3);
        assert!(found("trade") > 0 && found("command") > 0);
    }
}
