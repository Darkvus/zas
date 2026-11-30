use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Each kind of match is worth more than any length bonus of the kind below.
const EXACT: u32 = 6000;
const PREFIX: u32 = 5000;
const WORD_PREFIX: u32 = 4000;
const ALL_WORD_PREFIXES: u32 = 3500;
const INITIALS: u32 = 3000;
const SUBSTRING: u32 = 2000;
const SCATTERED: u32 = 1000;
const MAX_LENGTH_BONUS: u32 = 999;

/// How well a title matches a query. Greater is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Score(pub u32);

/// Lower-cases and strips accents, so that "Calculadora" matches "cálcu".
pub fn normalize(text: &str) -> String {
    text.nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// Scores `title` against `query`, or `None` when it does not match at all.
pub fn match_score(query: &str, title: &str) -> Option<Score> {
    let query = normalize(query);
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return None;
    }
    let phrase = terms.join(" ");
    let title = normalize(title);
    let kind = match_kind(&phrase, &terms, &title)?;
    let length = u32::try_from(title.chars().count()).unwrap_or(u32::MAX);
    Some(Score(kind + MAX_LENGTH_BONUS.saturating_sub(length)))
}

fn match_kind(phrase: &str, terms: &[&str], title: &str) -> Option<u32> {
    let words: Vec<&str> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let starts_a_word = |term: &str| words.iter().any(|w| w.starts_with(term));
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();

    if title == phrase {
        Some(EXACT)
    } else if title.starts_with(phrase) {
        Some(PREFIX)
    } else if starts_a_word(phrase) {
        Some(WORD_PREFIX)
    } else if terms.len() > 1 {
        if terms.iter().all(|t| starts_a_word(t)) {
            Some(ALL_WORD_PREFIXES)
        } else {
            terms.iter().all(|t| title.contains(t)).then_some(SUBSTRING)
        }
    } else if initials.starts_with(phrase) {
        Some(INITIALS)
    } else if title.contains(phrase) {
        Some(SUBSTRING)
    } else {
        // Letters spread over the title only count when the first one starts a
        // word; otherwise almost any long name matches a short query.
        starts_with_scattered(phrase, &words).then_some(SCATTERED)
    }
}

/// Whether the letters of `needle` appear in order, the first one opening a word.
fn starts_with_scattered(needle: &str, words: &[&str]) -> bool {
    let Some(first) = needle.chars().next() else {
        return false;
    };
    words
        .iter()
        .position(|word| word.starts_with(first))
        .is_some_and(|start| {
            let mut rest = words[start..].iter().flat_map(|word| word.chars());
            needle.chars().all(|n| rest.any(|h| h == n))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(query: &str, title: &str) -> Score {
        match_score(query, title).unwrap_or_else(|| panic!("{query:?} should match {title:?}"))
    }

    #[test]
    fn normalizes_case_and_accents() {
        assert_eq!(normalize("Configuración"), "configuracion");
        assert_eq!(normalize("ÑANDÚ"), "nandu");
    }

    #[test]
    fn ignores_case_and_accents_on_both_sides() {
        assert!(match_score("CONFIGURACION", "Configuración").is_some());
        assert!(match_score("cámara", "Camara").is_some());
    }

    #[test]
    fn rejects_what_does_not_match() {
        assert_eq!(match_score("xyz", "Calculator"), None);
        assert_eq!(match_score("calculatorx", "Calculator"), None);
    }

    #[test]
    fn empty_query_matches_nothing() {
        assert_eq!(match_score("", "Calculator"), None);
        assert_eq!(match_score("   ", "Calculator"), None);
    }

    #[test]
    fn ranks_match_kinds_from_exact_to_scattered() {
        let exact = score("code", "Code");
        let prefix = score("code", "CodeBlocks");
        let word = score("code", "Visual Studio Code");
        let inside = score("code", "Xcodebuild");
        let scattered = score("code", "Command Prompt Debug Extra");
        assert!(exact > prefix);
        assert!(prefix > word);
        assert!(word > inside);
        assert!(inside > scattered);
    }

    #[test]
    fn matches_initials() {
        assert!(score("vsc", "Visual Studio Code") > score("vsc", "Very Simple Calculator"));
        assert!(match_score("vsc", "Visual Studio Code").is_some());
    }

    #[test]
    fn scattered_letters_must_start_at_a_word() {
        assert!(match_score("pwsh", "Windows PowerShell").is_some());
        for noise in [
            "Minecraft Launcher",
            "Epic Games Launcher",
            "Directiva de seguridad local",
        ] {
            assert_eq!(match_score("calc", noise), None, "{noise}");
        }
    }

    #[test]
    fn matches_several_words_in_any_order() {
        assert!(match_score("code visual", "Visual Studio Code").is_some());
        assert_eq!(match_score("code zzz", "Visual Studio Code"), None);
    }

    #[test]
    fn prefers_the_shorter_title_within_a_kind() {
        assert!(score("note", "Notepad") > score("note", "Notepad Plus Plus Editor"));
    }
}
