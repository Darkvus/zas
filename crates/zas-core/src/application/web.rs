//! Quick links: `g rust traits` opens a web search, `gh` a GitHub search, and so on.
//! The keywords and their addresses are the user's to change in `settings.toml`.

use super::{Match, SearchSource};
use crate::domain::{Action, Entry, EntryKind, ResultId, Score};

/// One keyword and the address it opens. `{}` stands for what the user typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLink {
    pub keyword: String,
    pub name: String,
    pub url: String,
}

impl QuickLink {
    pub fn new(keyword: &str, name: &str, url: &str) -> Self {
        Self {
            keyword: keyword.into(),
            name: name.into(),
            url: url.into(),
        }
    }

    /// A link is usable when it is a web address with a place for the query.
    pub fn is_valid(&self) -> bool {
        let keyword = self.keyword.trim();
        !keyword.is_empty()
            && !keyword.contains(char::is_whitespace)
            && self.url.matches("{}").count() == 1
            && (self.url.starts_with("https://") || self.url.starts_with("http://"))
            && !self.url.contains(char::is_whitespace)
    }
}

pub fn default_links() -> Vec<QuickLink> {
    vec![
        QuickLink::new("g", "Google", "https://www.google.com/search?q={}"),
        QuickLink::new("gh", "GitHub", "https://github.com/search?q={}"),
        QuickLink::new(
            "yt",
            "YouTube",
            "https://www.youtube.com/results?search_query={}",
        ),
        QuickLink::new(
            "so",
            "Stack Overflow",
            "https://stackoverflow.com/search?q={}",
        ),
        QuickLink::new("maps", "Maps", "https://www.google.com/maps/search/{}"),
        QuickLink::new(
            "wiki",
            "Wikipedia",
            "https://en.wikipedia.org/w/index.php?search={}",
        ),
    ]
}

/// Percent-encodes everything but the characters that are safe in a URL.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub struct WebSource {
    links: Vec<QuickLink>,
}

impl WebSource {
    /// Invalid links are dropped, and the first of a keyword wins.
    pub fn new(links: Vec<QuickLink>) -> Self {
        let mut kept: Vec<QuickLink> = Vec::new();
        for link in links.into_iter().filter(QuickLink::is_valid) {
            if !kept
                .iter()
                .any(|k| k.keyword.eq_ignore_ascii_case(&link.keyword))
            {
                kept.push(link);
            }
        }
        Self { links: kept }
    }

    fn pick<'a>(&'a self, query: &'a str) -> Option<(&'a QuickLink, &'a str)> {
        let (word, rest) = query
            .trim_start()
            .split_once(char::is_whitespace)
            .unwrap_or((query.trim(), ""));
        let rest = rest.trim();
        self.links
            .iter()
            .find(|l| l.keyword.eq_ignore_ascii_case(word))
            .map(|l| (l, rest))
    }
}

impl SearchSource for WebSource {
    fn claims(&self, query: &str) -> bool {
        // Only with something to look for: a bare `g` is still an app search.
        self.pick(query).is_some_and(|(_, rest)| !rest.is_empty())
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some((link, rest)) = self.pick(query) else {
            return Vec::new();
        };
        if rest.is_empty() {
            return Vec::new();
        }
        let url = link.url.replace("{}", &encode(rest));
        let mut entry = Entry::new(
            ResultId(format!("web:{}:{rest}", link.keyword)),
            format!("{}: {rest}", link.name),
            EntryKind::Keyword,
            Action::OpenUrl { url: url.clone() },
        );
        entry.subtitle = Some(url.clone());
        entry.badge = Some("🌐".into());
        entry.alternatives = vec![Action::Copy { text: url }];
        vec![Match {
            entry,
            score: Score(9000),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> WebSource {
        WebSource::new(default_links())
    }

    fn url(found: &[Match]) -> String {
        match &found[0].entry.action {
            Action::OpenUrl { url } => url.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn opens_the_search_with_the_query_encoded() {
        let found = source().search("g rust & traits/é");
        assert_eq!(
            url(&found),
            "https://www.google.com/search?q=rust%20%26%20traits%2F%C3%A9"
        );
    }

    #[test]
    fn the_keyword_needs_something_to_search() {
        let s = source();
        assert!(!s.claims("g"));
        assert!(!s.claims("g   "));
        assert!(s.claims("GH zas"));
        assert!(!s.claims("google zas"));
    }

    #[test]
    fn a_query_cannot_leave_its_place_in_the_address() {
        let found = source().search("g a#b?c=d");
        assert_eq!(url(&found), "https://www.google.com/search?q=a%23b%3Fc%3Dd");
    }

    #[test]
    fn links_that_are_not_web_addresses_are_dropped() {
        let s = WebSource::new(vec![
            QuickLink::new("a", "A", "file:///c:/{}"),
            QuickLink::new("b", "B", "https://x.test/"),
            QuickLink::new("c", "C", "javascript:{}"),
            QuickLink::new("d d", "D", "https://x.test/{}"),
            QuickLink::new("e", "E", "https://x.test/{}"),
            QuickLink::new("E", "again", "https://y.test/{}"),
        ]);
        assert_eq!(s.links.len(), 1);
        assert_eq!(s.links[0].name, "E");
    }

    #[test]
    fn the_address_can_be_copied_instead() {
        let found = source().search("yt lofi");
        assert_eq!(found[0].entry.alternatives.len(), 1);
    }
}
