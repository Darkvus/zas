//! Snippets: pieces of text kept under a keyword, with placeholders that are filled
//! in when the snippet is used.

/// The date and time on the user's clock, down to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl LocalTime {
    /// `2026-03-07`
    pub fn date(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// `09:05`, on a 24 hour clock.
    pub fn time(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// A text kept under a keyword. `text` may hold `{date}`, `{time}` and `{clipboard}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub keyword: String,
    pub name: String,
    pub text: String,
}

impl Snippet {
    /// A snippet needs a one word keyword and something to insert.
    pub fn is_valid(&self) -> bool {
        let keyword = self.keyword.trim();
        !keyword.is_empty() && !keyword.contains(char::is_whitespace) && !self.text.is_empty()
    }

    /// Whether the text asks for what is on the clipboard.
    pub fn uses_clipboard(&self) -> bool {
        self.text.contains("{clipboard}")
    }
}

/// Fills in `{date}`, `{time}` and `{clipboard}`. Any other braces stay as they are,
/// and what is filled in is never read for placeholders again, so a clipboard that
/// holds `{date}` is inserted as it is. `clipboard` is only asked for when the text
/// uses it, and then once.
pub fn expand(text: &str, now: &LocalTime, clipboard: &dyn Fn() -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut pasted: Option<String> = None;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let here = &rest[start..];
        if let Some(tail) = here.strip_prefix("{date}") {
            out.push_str(&now.date());
            rest = tail;
        } else if let Some(tail) = here.strip_prefix("{time}") {
            out.push_str(&now.time());
            rest = tail;
        } else if let Some(tail) = here.strip_prefix("{clipboard}") {
            out.push_str(pasted.get_or_insert_with(|| clipboard().unwrap_or_default()));
            rest = tail;
        } else {
            out.push('{');
            rest = &here[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const NOW: LocalTime = LocalTime {
        year: 2026,
        month: 3,
        day: 7,
        hour: 9,
        minute: 5,
    };

    fn none() -> Option<String> {
        None
    }

    #[test]
    fn the_date_and_the_time_are_filled_in_with_leading_zeros() {
        assert_eq!(
            expand("On {date} at {time}.", &NOW, &none),
            "On 2026-03-07 at 09:05."
        );
        assert_eq!(expand("{date}{date}", &NOW, &none), "2026-03-072026-03-07");
    }

    #[test]
    fn the_clipboard_is_inserted_and_empty_when_there_is_none() {
        let clip = || Some("hello".to_owned());
        assert_eq!(expand("[{clipboard}]", &NOW, &clip), "[hello]");
        assert_eq!(expand("[{clipboard}]", &NOW, &none), "[]");
    }

    #[test]
    fn what_is_filled_in_is_not_expanded_again() {
        let clip = || Some("{date} {clipboard}".to_owned());
        assert_eq!(expand("{clipboard}", &NOW, &clip), "{date} {clipboard}");
    }

    #[test]
    fn other_braces_and_unfinished_placeholders_stay() {
        let text = "fn a() { {name} {date {{time}} } {";
        assert_eq!(
            expand(text, &NOW, &none),
            "fn a() { {name} {date {09:05} } {"
        );
    }

    #[test]
    fn the_clipboard_is_read_once_and_only_when_used() {
        let reads = Cell::new(0);
        let clip = || {
            reads.set(reads.get() + 1);
            Some("x".to_owned())
        };
        expand("{date}", &NOW, &clip);
        assert_eq!(reads.get(), 0);
        expand("{clipboard}{clipboard}", &NOW, &clip);
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn text_without_placeholders_and_non_ascii_text_is_untouched() {
        assert_eq!(
            expand("Hola, señor ñ 日本 {", &NOW, &none),
            "Hola, señor ñ 日本 {"
        );
        assert_eq!(expand("", &NOW, &none), "");
    }

    #[test]
    fn a_snippet_needs_a_one_word_keyword_and_a_text() {
        let snippet = |keyword: &str, text: &str| Snippet {
            keyword: keyword.into(),
            name: "n".into(),
            text: text.into(),
        };
        assert!(snippet("sig", "Regards").is_valid());
        assert!(!snippet("", "Regards").is_valid());
        assert!(!snippet("two words", "Regards").is_valid());
        assert!(!snippet("sig", "").is_valid());
        assert!(snippet("a", "{clipboard}").uses_clipboard());
        assert!(!snippet("a", "{date}").uses_clipboard());
    }
}
