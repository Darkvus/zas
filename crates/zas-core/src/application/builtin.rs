//! What Zas does by itself, offered in the list like any command.

use std::path::PathBuf;

use super::{Match, SearchSource};
use crate::domain::{match_score, Action, Entry, EntryKind, Message, ResultId, Score};

/// Shown, when nothing is typed, after the user's own commands.
const IDLE: u32 = 10;
/// Letters spread over a word do not count here: a suggestion has to look like
/// what was typed, or "capt" would also offer the commands folder.
const MIN_FIT: u32 = 2000;

pub struct Builtin {
    commands_folder: PathBuf,
    snippets_file: PathBuf,
}

struct Item {
    id: &'static str,
    title: &'static str,
    hint: &'static str,
    badge: &'static str,
    /// Words that find it, in the languages of the catalogs.
    words: &'static [&'static str],
}

const CAPTURE: Item = Item {
    id: "builtin:capture",
    title: "builtin.capture",
    hint: "builtin.captureHint",
    badge: "✂",
    words: &[
        "capture",
        "screenshot",
        "captura",
        "pantalla",
        "recorte",
        "print screen",
    ],
};

const CAPTURE_ALL: Item = Item {
    id: "builtin:captureAll",
    title: "builtin.captureAll",
    hint: "builtin.captureAllHint",
    badge: "▣",
    words: &[
        "all screens",
        "every screen",
        "full screen",
        "todas las pantallas",
        "pantalla completa",
    ],
};

const CAPTURE_DELAY: Item = Item {
    id: "builtin:captureDelay",
    title: "builtin.captureDelay",
    hint: "builtin.captureDelayHint",
    badge: "⏱",
    words: &["delay", "timer", "retardo", "temporizador", "retrasada"],
};

/// How long the delayed screenshot waits.
const DELAY_SECONDS: u32 = 5;

const COMMANDS_FOLDER: Item = Item {
    id: "builtin:commands",
    title: "builtin.commandsFolder",
    hint: "builtin.commandsFolderHint",
    badge: ">_",
    words: &[
        "commands",
        "scripts",
        "folder",
        "comandos",
        "carpeta",
        "extensiones",
    ],
};

const SNIPPETS_FILE: Item = Item {
    id: "builtin:snippets",
    title: "builtin.snippetsFile",
    hint: "builtin.snippetsFileHint",
    badge: "¶",
    words: &[
        "snippets",
        "edit snippets",
        "snippets file",
        "text shortcuts",
        "fragmentos",
        "editar snippets",
        "editar fragmentos",
    ],
};

const SETTINGS: Item = Item {
    id: "builtin:settings",
    title: "builtin.settings",
    hint: "builtin.settingsHint",
    badge: "⚙",
    words: &[
        "settings",
        "preferences",
        "options",
        "ajustes",
        "configuracion",
        "preferencias",
    ],
};

impl Builtin {
    pub fn new(commands_folder: PathBuf, snippets_file: PathBuf) -> Self {
        Self {
            commands_folder,
            snippets_file,
        }
    }

    fn entry(&self, item: &Item, action: Action) -> Entry {
        let mut entry = Entry::new(
            ResultId(item.id.into()),
            // The window shows the translated title; this is for anything else.
            item.id.into(),
            EntryKind::Keyword,
            action,
        );
        entry.reason = Some(Message::new(item.title));
        entry.hint = Some(Message::new(item.hint));
        entry.badge = Some(item.badge.into());
        entry
    }
}

impl SearchSource for Builtin {
    fn search(&self, query: &str) -> Vec<Match> {
        let wanted = [
            (&CAPTURE, Action::Capture),
            (&CAPTURE_ALL, Action::CaptureAll),
            (
                &CAPTURE_DELAY,
                Action::CaptureAfter {
                    seconds: DELAY_SECONDS,
                },
            ),
            (&SETTINGS, Action::Settings),
            (
                &COMMANDS_FOLDER,
                Action::OpenPath {
                    path: self.commands_folder.to_string_lossy().into_owned(),
                },
            ),
            (
                &SNIPPETS_FILE,
                Action::OpenPath {
                    path: self.snippets_file.to_string_lossy().into_owned(),
                },
            ),
        ];
        wanted
            .into_iter()
            .filter_map(|(item, action)| {
                let score = if query.trim().is_empty() {
                    Score(IDLE)
                } else {
                    item.words
                        .iter()
                        .filter_map(|word| match_score(query, word))
                        .filter(|score| score.0 >= MIN_FIT)
                        .max()?
                };
                Some(Match {
                    entry: self.entry(item, action),
                    score,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin() -> Builtin {
        Builtin::new(
            PathBuf::from("C:\\Zas\\commands"),
            PathBuf::from("C:\\Zas\\snippets.toml"),
        )
    }

    fn ids(query: &str) -> Vec<String> {
        builtin()
            .search(query)
            .into_iter()
            .map(|m| m.entry.id.0)
            .collect()
    }

    #[test]
    fn lists_what_zas_can_do_when_nothing_is_typed() {
        let all = [
            "builtin:capture",
            "builtin:captureAll",
            "builtin:captureDelay",
            "builtin:settings",
            "builtin:commands",
            "builtin:snippets",
        ];
        assert_eq!(ids(""), all);
        assert_eq!(ids("   "), all);
    }

    #[test]
    fn is_found_by_words_in_either_language() {
        for query in ["capt", "screens", "captura", "recor"] {
            assert_eq!(
                ids(query).first().map(String::as_str),
                Some("builtin:capture"),
                "{query}"
            );
        }
        assert_eq!(ids("all screens"), ["builtin:captureAll"]);
        assert_eq!(ids("todas las panta"), ["builtin:captureAll"]);
        assert_eq!(ids("timer"), ["builtin:captureDelay"]);
        assert_eq!(ids("retardo"), ["builtin:captureDelay"]);
        for query in ["settin", "ajust", "prefer", "configur"] {
            assert_eq!(ids(query), ["builtin:settings"], "{query}");
        }
        for query in ["scripts", "coman", "carp"] {
            assert_eq!(ids(query), ["builtin:commands"], "{query}");
        }
        for query in ["snippets", "edit snip", "editar frag"] {
            assert_eq!(ids(query), ["builtin:snippets"], "{query}");
        }
        assert!(ids("zzz").is_empty());
    }

    #[test]
    fn the_actions_are_what_the_titles_promise() {
        let found = builtin().search("");
        assert_eq!(found[0].entry.action, Action::Capture);
        assert_eq!(
            found[4].entry.action,
            Action::OpenPath {
                path: "C:\\Zas\\commands".into()
            }
        );
        assert_eq!(
            found[5].entry.action,
            Action::OpenPath {
                path: "C:\\Zas\\snippets.toml".into()
            }
        );
        for item in &found {
            assert_eq!(item.entry.kind, EntryKind::Keyword);
            assert!(item.entry.reason.is_some() && item.entry.hint.is_some());
        }
    }

    #[test]
    fn every_text_has_a_translation() {
        use crate::application::translate;
        use crate::domain::Locale;
        for found in builtin().search("") {
            for message in [found.entry.reason.unwrap(), found.entry.hint.unwrap()] {
                for locale in Locale::ALL {
                    assert_ne!(translate(locale, &message), message.key, "{locale:?}");
                }
            }
        }
    }
}
