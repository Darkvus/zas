//! What the UI receives. It translates messages itself, from the same catalogs.

use std::collections::BTreeMap;

use serde::Serialize;
use zas_core::domain::{format_size, EntryKind, FileContent, Message, Preview};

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
        EntryKind::Snippet => "snippet",
        EntryKind::Emoji => "emoji",
        EntryKind::Help => "help",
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
    /// Whether the preview pane is on.
    pub preview: bool,
}

/// What the preview pane shows. The dates and the text around them are the UI's.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PreviewView {
    #[serde(rename_all = "camelCase")]
    Project {
        place: String,
        path: String,
        branch: Option<String>,
        dirty: bool,
        commits: Vec<String>,
        readme: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    File {
        path: String,
        /// Already formatted, such as `1.5 KB`.
        size: Option<String>,
        /// Seconds since 1970.
        modified: Option<u64>,
        /// `text`, `binary`, `folder` or `unreadable`.
        content: &'static str,
        text: Option<String>,
        truncated: bool,
    },
    #[serde(rename_all = "camelCase")]
    Clip { text: String, chars: usize },
}

impl From<Preview> for PreviewView {
    fn from(preview: Preview) -> Self {
        match preview {
            Preview::Project {
                place,
                path,
                branch,
                dirty,
                commits,
                readme,
            } => Self::Project {
                place,
                path,
                branch,
                dirty,
                commits,
                readme,
            },
            Preview::File {
                path,
                size,
                modified,
                content,
            } => {
                let (content, text, truncated) = match content {
                    FileContent::Text { text, truncated } => ("text", Some(text), truncated),
                    FileContent::Binary => ("binary", None, false),
                    FileContent::Folder => ("folder", None, false),
                    FileContent::Unreadable => ("unreadable", None, false),
                };
                Self::File {
                    path,
                    size: size.map(format_size),
                    modified,
                    content,
                    text,
                    truncated,
                }
            }
            Preview::Clip { text, chars } => Self::Clip { text, chars },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_preview_reaches_the_ui_with_its_size_written_out() {
        let view = PreviewView::from(Preview::File {
            path: "C:\\a.txt".into(),
            size: Some(1536),
            modified: Some(5),
            content: FileContent::Text {
                text: "hi".into(),
                truncated: true,
            },
        });
        let PreviewView::File {
            size,
            content,
            text,
            truncated,
            ..
        } = view
        else {
            panic!("file expected");
        };
        assert_eq!(size.as_deref(), Some("1.5 KB"));
        assert_eq!(
            (content, text.as_deref(), truncated),
            ("text", Some("hi"), true)
        );
    }

    #[test]
    fn a_binary_file_has_no_text() {
        let view = PreviewView::from(Preview::File {
            path: "x".into(),
            size: None,
            modified: None,
            content: FileContent::Binary,
        });
        let PreviewView::File { content, text, .. } = view else {
            panic!("file expected");
        };
        assert_eq!((content, text), ("binary", None));
    }
}
