//! The catalogs in `locales/`, shared with the UI.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::domain::{Locale, Message};

type Catalog = BTreeMap<String, String>;

/// The message in the given language. English fills any gap.
pub fn translate(locale: Locale, message: &Message) -> String {
    let Some(template) = catalog(locale)
        .get(message.key)
        .or_else(|| catalog(Locale::En).get(message.key))
    else {
        return message.key.into();
    };
    // One pass over the template, so braces inside a value stay as they are.
    let mut pieces = template.split("{{");
    let mut text = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let filled = piece.split_once("}}").and_then(|(name, rest)| {
            let (_, value) = message.params.iter().find(|(n, _)| *n == name)?;
            Some((value, rest))
        });
        match filled {
            Some((value, rest)) => {
                text.push_str(value);
                text.push_str(rest);
            }
            None => {
                text.push_str("{{");
                text.push_str(piece);
            }
        }
    }
    text
}

fn catalog(locale: Locale) -> &'static Catalog {
    static CATALOGS: OnceLock<[Catalog; 2]> = OnceLock::new();
    let catalogs = CATALOGS.get_or_init(|| {
        [
            include_str!("../../../../locales/en.json"),
            include_str!("../../../../locales/es.json"),
        ]
        // The tests below fail the build before an unreadable catalog can ship.
        .map(|text| serde_json::from_str(text).expect("a bundled catalog is not valid"))
    });
    match locale {
        Locale::En => &catalogs[0],
        Locale::Es => &catalogs[1],
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split("{{")
            .skip(1)
            .filter_map(|rest| rest.split_once("}}"))
            .map(|(name, _)| name)
            .collect()
    }

    #[test]
    fn every_language_has_the_same_keys_and_placeholders() {
        let english = catalog(Locale::En);
        for locale in Locale::ALL {
            let other = catalog(locale);
            assert_eq!(
                english.keys().collect::<Vec<_>>(),
                other.keys().collect::<Vec<_>>(),
                "{locale:?}"
            );
            for (key, text) in other {
                assert!(!text.trim().is_empty(), "{locale:?} {key} is blank");
                assert_eq!(
                    placeholders(text),
                    placeholders(&english[key]),
                    "{locale:?} {key}"
                );
            }
        }
    }

    #[test]
    fn translates_and_fills_placeholders() {
        let message = Message::new("error.runFailed").with("reason", 5);
        assert_eq!(translate(Locale::En, &message), "Could not open it: 5");
        assert_eq!(translate(Locale::Es, &message), "No se pudo abrir: 5");
    }

    #[test]
    fn inserted_values_are_not_expanded_again() {
        let message = Message::new("error.settingsRead")
            .with("path", "{{reason}}")
            .with("reason", "denied");
        assert_eq!(
            translate(Locale::En, &message),
            "Cannot read {{reason}}: denied"
        );
    }

    #[test]
    fn an_unknown_key_is_shown_as_it_is() {
        assert_eq!(translate(Locale::Es, &Message::new("nope")), "nope");
    }
}
