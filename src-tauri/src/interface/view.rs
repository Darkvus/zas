//! What the UI receives. It translates messages itself, from the same catalogs.

use std::collections::BTreeMap;

use serde::Serialize;
use zas_core::domain::{EntryKind, Message};

/// Tells the UI that the language or the shortcut changed.
pub const SETTINGS_CHANGED: &str = "settings-changed";

#[derive(Debug, Serialize)]
pub struct MessageView {
    key: &'static str,
    params: BTreeMap<&'static str, String>,
}

impl From<Message> for MessageView {
    fn from(message: Message) -> Self {
        Self {
            key: message.key,
            params: message.params.into_iter().collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ResultView {
    pub id: String,
    pub title: String,
    pub kind: &'static str,
}

pub fn kind_name(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Application => "application",
    }
}

#[derive(Debug, Serialize)]
pub struct StatusView {
    pub hotkey: String,
    /// Why the shortcut or the settings need the user's attention.
    pub problem: Option<MessageView>,
    pub locale: &'static str,
}
