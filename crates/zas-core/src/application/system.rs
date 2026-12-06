//! `lock`, `sleep`, `restart`, `shutdown`, `sign out`, `empty recycle bin` and `ip`.
//!
//! What loses work asks first, without a dialog: the result only types
//! `confirm restart` in the box, and that query is the one that restarts.

use std::net::UdpSocket;

use super::{Match, SearchSource};
use crate::domain::{
    match_score, normalize, Action, Entry, EntryKind, Message, ResultId, Score, SystemCommand,
};

/// A suggestion has to look like what was typed.
const MIN_FIT: u32 = 2000;
const CONFIRM: [&str; 2] = ["confirm", "confirmar"];

struct Item {
    id: &'static str,
    command: SystemCommand,
    title: &'static str,
    badge: &'static str,
    words: &'static [&'static str],
}

const ITEMS: [Item; 6] = [
    Item {
        id: "system:lock",
        command: SystemCommand::Lock,
        title: "system.lock",
        badge: "🔒",
        words: &["lock", "bloquear"],
    },
    Item {
        id: "system:sleep",
        command: SystemCommand::Sleep,
        title: "system.sleep",
        badge: "☾",
        words: &["sleep", "suspend", "suspender", "dormir"],
    },
    Item {
        id: "system:signout",
        command: SystemCommand::SignOut,
        title: "system.signOut",
        badge: "⇥",
        words: &["sign out", "log out", "logout", "cerrar sesion"],
    },
    Item {
        id: "system:restart",
        command: SystemCommand::Restart,
        title: "system.restart",
        badge: "↻",
        words: &["restart", "reboot", "reiniciar"],
    },
    Item {
        id: "system:shutdown",
        command: SystemCommand::Shutdown,
        title: "system.shutdown",
        badge: "⏻",
        words: &["shutdown", "shut down", "power off", "apagar"],
    },
    Item {
        id: "system:recycle",
        command: SystemCommand::EmptyRecycleBin,
        title: "system.recycle",
        badge: "🗑",
        words: &[
            "empty recycle bin",
            "recycle bin",
            "vaciar papelera",
            "papelera",
        ],
    },
];

pub struct SystemSource {
    ip: Box<dyn Fn() -> Option<String> + Send + Sync>,
}

impl Default for SystemSource {
    fn default() -> Self {
        Self {
            ip: Box::new(local_ip),
        }
    }
}

/// The address the machine uses to reach the network. A UDP socket only picks a
/// route when it connects: nothing is sent.
fn local_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

/// The query without a leading `confirm`, and whether it had one.
fn unconfirmed(query: &str) -> (bool, String) {
    let query = normalize(query);
    let query = query.trim();
    for word in CONFIRM {
        if let Some(rest) = query.strip_prefix(word) {
            if rest.starts_with(' ') {
                return (true, rest.trim().to_owned());
            }
        }
    }
    (false, query.to_owned())
}

impl SystemSource {
    #[cfg(test)]
    fn with_ip(ip: impl Fn() -> Option<String> + Send + Sync + 'static) -> Self {
        Self { ip: Box::new(ip) }
    }

    fn entry(item: &Item, action: Action, confirm: bool) -> Entry {
        let hint = if confirm {
            "system.confirmHint"
        } else {
            "system.runHint"
        };
        let mut entry = Entry::new(
            ResultId(if confirm {
                format!("{}:confirm", item.id)
            } else {
                item.id.into()
            }),
            item.id.into(),
            EntryKind::Keyword,
            action,
        );
        entry.reason = Some(Message::new(item.title));
        entry.hint = Some(Message::new(hint));
        entry.badge = Some(item.badge.into());
        entry
    }
}

impl SearchSource for SystemSource {
    fn claims(&self, query: &str) -> bool {
        // Only the confirmation is exclusive: it must not offer anything else.
        unconfirmed(query).0
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let (confirmed, rest) = unconfirmed(query);
        let mut found = Vec::new();
        if rest.is_empty() {
            return found;
        }
        if !confirmed && rest == "ip" {
            if let Some(ip) = (self.ip)() {
                let mut entry = Entry::new(
                    ResultId("system:ip".into()),
                    ip.clone(),
                    EntryKind::Keyword,
                    Action::Copy { text: ip },
                );
                entry.reason = None;
                entry.subtitle = Some("IP".into());
                entry.badge = Some("⌁".into());
                found.push(Match {
                    entry,
                    score: Score(9000),
                });
            }
        }
        for item in &ITEMS {
            let Some(score) = item
                .words
                .iter()
                .filter_map(|word| match_score(&rest, word))
                .filter(|score| score.0 >= MIN_FIT)
                .max()
            else {
                continue;
            };
            let entry = if !item.command.needs_confirmation() || confirmed {
                Self::entry(item, Action::System(item.command), false)
            } else {
                let word = item.words[0];
                Self::entry(
                    item,
                    Action::Complete {
                        text: format!("confirm {word}"),
                    },
                    true,
                )
            };
            found.push(Match { entry, score });
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> SystemSource {
        SystemSource::with_ip(|| Some("192.168.1.7".into()))
    }

    fn action(query: &str) -> Action {
        source().search(query).remove(0).entry.action
    }

    #[test]
    fn lock_and_sleep_run_at_once() {
        assert_eq!(action("lock"), Action::System(SystemCommand::Lock));
        assert_eq!(action("bloq"), Action::System(SystemCommand::Lock));
        assert_eq!(action("sleep"), Action::System(SystemCommand::Sleep));
    }

    #[test]
    fn what_loses_work_only_asks_to_confirm() {
        for query in [
            "restart",
            "shutdown",
            "sign out",
            "empty recycle bin",
            "reiniciar",
        ] {
            assert!(
                matches!(action(query), Action::Complete { .. }),
                "{query} must not run on the first Enter"
            );
        }
    }

    #[test]
    fn the_confirmation_is_the_query_that_runs_it() {
        let Action::Complete { text } = action("restart") else {
            panic!()
        };
        let s = source();
        assert!(s.claims(&text));
        assert_eq!(
            s.search(&text).remove(0).entry.action,
            Action::System(SystemCommand::Restart)
        );
        assert_eq!(
            action("confirmar apagar"),
            Action::System(SystemCommand::Shutdown)
        );
    }

    #[test]
    fn confirming_something_unknown_does_nothing() {
        assert!(source().search("confirm xyzzy").is_empty());
        assert!(source().search("confirm").is_empty());
        assert!(!source().claims("confirmation"));
    }

    #[test]
    fn restart_does_not_offer_shutdown() {
        let found = source().search("restart");
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn ip_copies_the_address() {
        assert_eq!(
            action("ip"),
            Action::Copy {
                text: "192.168.1.7".into()
            }
        );
        let none = SystemSource::with_ip(|| None);
        assert!(none.search("ip").is_empty());
    }

    #[test]
    fn nothing_is_offered_for_an_empty_box() {
        assert!(source().search("").is_empty());
    }

    #[test]
    fn every_text_has_a_translation() {
        use crate::application::translate;
        use crate::domain::Locale;
        for item in &ITEMS {
            for key in [item.title, "system.runHint", "system.confirmHint"] {
                for locale in Locale::ALL {
                    let message = Message::new(key);
                    assert_ne!(translate(locale, &message), key, "{key} {locale:?}");
                }
            }
        }
    }
}
