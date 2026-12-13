//! What the UI receives. It translates messages itself, from the same catalogs.

use std::collections::BTreeMap;

use serde::Serialize;
use zas_core::domain::{EntryKind, Message};

/// Tells the UI that the language or the shortcut changed.
pub const SETTINGS_CHANGED: &str = "settings-changed";

#[derive(Debug, Clone, Serialize)]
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
    /// Replaces the name of the kind under the title.
    pub subtitle: Option<String>,
    /// Replaces the title with a translated message.
    pub reason: Option<MessageView>,
    /// Replaces the name of the kind under the title, translated.
    pub hint: Option<MessageView>,
    /// What the tile beside the title shows, instead of its first letter.
    pub badge: Option<String>,
    /// The application whose icon the tile shows.
    pub icon: Option<String>,
    pub kind: &'static str,
}

pub fn kind_name(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Application => "application",
        EntryKind::Keyword => "keyword",
        EntryKind::Script => "script",
        EntryKind::ScriptError => "scriptError",
        EntryKind::Project => "project",
        EntryKind::Port => "port",
        EntryKind::Window => "window",
        EntryKind::File => "file",
        EntryKind::Clip => "clip",
        EntryKind::Calculation => "calculation",
    }
}

/// What the window does after a result was run.
#[derive(Debug, Serialize)]
pub struct RanView {
    /// Text to put in the search box, for a suggestion.
    pub complete: Option<String>,
    /// To show for a moment before the window closes.
    pub notice: Option<MessageView>,
}

/// How the windows look.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeView {
    /// `system`, `light` or `dark`.
    pub theme: &'static str,
    /// `#rrggbb`, when the user chose one that can be read.
    pub accent: Option<String>,
    /// The colour of text on the accent.
    pub on_accent: Option<String>,
    /// `solid`, `mica` or `acrylic`.
    pub backdrop: &'static str,
}

#[derive(Debug, Serialize)]
pub struct StatusView {
    pub theme: ThemeView,
    pub hotkey: String,
    /// Why the shortcut or the settings need the user's attention.
    pub problem: Option<MessageView>,
    pub locale: &'static str,
}
