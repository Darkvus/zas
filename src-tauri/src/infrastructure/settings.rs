//! The settings file, `settings.toml`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use zas_core::domain::{Backdrop, LanguagePreference, Message, ThemePreference};

pub const DEFAULT_HOTKEY: &str = "Win+Space";
pub const DEFAULT_CAPTURE_HOTKEY: &str = "PrintScreen";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub hotkey: String,
    /// Starts a screenshot. Empty turns the screenshot off.
    pub capture_hotkey: String,
    /// What edits the commands: an editor's id, or `auto`.
    pub editor: String,
    /// `system`, `en` or `es`.
    #[serde(with = "language")]
    pub language: LanguagePreference,
    /// Folders of the WSL distributions searched for git projects. `~` is the
    /// user's home folder in each distribution.
    pub project_roots: Vec<String>,
    /// Keywords that open a web search, such as `g rust` or `yt lofi`.
    pub quick_links: Vec<QuickLinkSetting>,
    /// Ask GitHub once a day whether a newer release exists. Off until the user
    /// turns it on: it is the only request to the network.
    pub check_updates: bool,
    /// Download the European Central Bank's exchange rates once a day, so that
    /// `20 usd to eur` works. Off until the user turns it on: with the update check
    /// it is the only request to the network.
    pub currency_rates: bool,
    /// Remember what is copied, in memory only, so that `clip` can find it.
    pub clipboard_history: bool,
    /// Show a preview of the selected project, file or clipboard entry beside the
    /// results.
    pub preview: bool,
    /// Folders of Windows searched for git projects. `%NAME%` is an environment
    /// variable.
    pub windows_project_roots: Vec<String>,
    /// `system`, `light` or `dark`.
    #[serde(with = "theme")]
    pub theme: ThemePreference,
    /// `#RRGGBB`, kept as written: one that cannot be read is ignored and reported,
    /// not a reason to refuse the whole file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// `solid`, `mica` or `acrylic`.
    #[serde(with = "backdrop")]
    pub backdrop: Backdrop,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.into(),
            capture_hotkey: DEFAULT_CAPTURE_HOTKEY.into(),
            editor: super::editors::AUTO.into(),
            language: LanguagePreference::System,
            project_roots: zas_core::application::DEFAULT_ROOTS
                .map(String::from)
                .into(),
            check_updates: false,
            currency_rates: false,
            quick_links: zas_core::application::default_links()
                .into_iter()
                .map(QuickLinkSetting::from)
                .collect(),
            clipboard_history: true,
            preview: true,
            windows_project_roots: zas_core::application::DEFAULT_WINDOWS_ROOTS
                .map(String::from)
                .into(),
            theme: ThemePreference::System,
            accent: None,
            backdrop: Backdrop::Solid,
        }
    }
}

/// A quick link as written in `settings.toml`; `{}` in `url` is the query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickLinkSetting {
    pub keyword: String,
    pub name: String,
    pub url: String,
}

impl From<zas_core::application::QuickLink> for QuickLinkSetting {
    fn from(link: zas_core::application::QuickLink) -> Self {
        Self {
            keyword: link.keyword,
            name: link.name,
            url: link.url,
        }
    }
}

impl From<QuickLinkSetting> for zas_core::application::QuickLink {
    fn from(link: QuickLinkSetting) -> Self {
        Self {
            keyword: link.keyword,
            name: link.name,
            url: link.url,
        }
    }
}

mod language {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};
    use zas_core::domain::LanguagePreference;

    pub fn serialize<S: Serializer>(
        value: &LanguagePreference,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(value.as_str())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguagePreference, D::Error> {
        let text = String::deserialize(deserializer)?;
        LanguagePreference::parse(&text).ok_or_else(|| {
            D::Error::custom(format!("language must be system, en or es, not {text:?}"))
        })
    }
}

mod theme {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};
    use zas_core::domain::ThemePreference;

    pub fn serialize<S: Serializer>(
        value: &ThemePreference,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(value.as_str())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ThemePreference, D::Error> {
        let text = String::deserialize(deserializer)?;
        ThemePreference::parse(&text).ok_or_else(|| {
            D::Error::custom(format!("theme must be system, light or dark, not {text:?}"))
        })
    }
}

mod backdrop {
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};
    use zas_core::domain::Backdrop;

    pub fn serialize<S: Serializer>(value: &Backdrop, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(value.as_str())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Backdrop, D::Error> {
        let text = String::deserialize(deserializer)?;
        Backdrop::parse(&text).ok_or_else(|| {
            D::Error::custom(format!(
                "backdrop must be solid, mica or acrylic, not {text:?}"
            ))
        })
    }
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(directory: &Path) -> Self {
        Self {
            path: directory.join("settings.toml"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Reads the file, creating it with the defaults the first time. A file that
    /// cannot be understood is reported and left untouched.
    pub fn load(&self) -> Result<Settings, Message> {
        match fs::read_to_string(&self.path) {
            Ok(text) => {
                toml::from_str(&text).map_err(|error| self.problem("error.settingsInvalid", error))
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let settings = Settings::default();
                self.save(&settings)?;
                Ok(settings)
            }
            Err(error) => Err(self.problem("error.settingsRead", error)),
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<(), Message> {
        let text = toml::to_string_pretty(settings)
            .map_err(|error| self.problem("error.settingsWrite", error))?;
        let write = || -> std::io::Result<()> {
            if let Some(directory) = self.path.parent() {
                fs::create_dir_all(directory)?;
            }
            fs::write(&self.path, text)
        };
        write().map_err(|error| self.problem("error.settingsWrite", error))
    }

    fn problem(&self, key: &'static str, reason: impl ToString) -> Message {
        Message::new(key)
            .with("path", self.path.display())
            .with("reason", reason)
    }
}

#[cfg(test)]
mod tests {
    use zas_core::domain::Locale;

    use super::*;

    /// A store in its own temporary directory, removed when the test ends.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("zas-{name}-{}", std::process::id()));
            Self(path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("Could not remove {}: {error}", self.0.display());
            }
        }
    }

    #[test]
    fn creates_the_file_with_defaults() {
        let temp = Temp::new("defaults");
        let store = SettingsStore::new(&temp.0);
        assert_eq!(store.load(), Ok(Settings::default()));
        assert!(fs::read_to_string(store.path())
            .unwrap()
            .contains("Win+Space"));
    }

    #[test]
    fn reads_back_what_it_saved() {
        let temp = Temp::new("roundtrip");
        let store = SettingsStore::new(&temp.0);
        let settings = Settings {
            hotkey: "Ctrl+Shift+Space".into(),
            capture_hotkey: String::new(),
            editor: "notepad".into(),
            language: LanguagePreference::Fixed(Locale::Es),
            project_roots: vec!["~/code".into()],
            check_updates: true,
            currency_rates: true,
            clipboard_history: false,
            preview: false,
            windows_project_roots: vec!["%USERPROFILE%\\code".into()],
            theme: ThemePreference::Dark,
            accent: Some("#ff8800".into()),
            backdrop: Backdrop::Mica,
            quick_links: vec![QuickLinkSetting {
                keyword: "d".into(),
                name: "Docs".into(),
                url: "https://docs.rs/{}".into(),
            }],
        };
        store.save(&settings).unwrap();
        assert_eq!(store.load(), Ok(settings));
    }

    #[test]
    fn accepts_a_file_written_before_the_language_setting() {
        let temp = Temp::new("older");
        let store = SettingsStore::new(&temp.0);
        fs::create_dir_all(&temp.0).unwrap();
        fs::write(store.path(), "hotkey = 'Win+Space'").unwrap();
        assert_eq!(store.load(), Ok(Settings::default()));
    }

    #[test]
    fn reads_the_look_from_the_file() {
        let temp = Temp::new("look");
        let store = SettingsStore::new(&temp.0);
        fs::create_dir_all(&temp.0).unwrap();
        fs::write(
            store.path(),
            "theme = 'light'\naccent = '#12ab34'\nbackdrop = 'acrylic'",
        )
        .unwrap();
        let settings = store.load().unwrap();
        assert_eq!(settings.theme, ThemePreference::Light);
        assert_eq!(settings.accent.as_deref(), Some("#12ab34"));
        assert_eq!(settings.backdrop, Backdrop::Acrylic);
    }

    #[test]
    fn rejects_an_unknown_theme_or_backdrop() {
        let temp = Temp::new("badlook");
        let store = SettingsStore::new(&temp.0);
        fs::create_dir_all(&temp.0).unwrap();
        for text in ["theme = 'sepia'", "backdrop = 'glass'"] {
            fs::write(store.path(), text).unwrap();
            assert_eq!(store.load().unwrap_err().key, "error.settingsInvalid");
        }
    }

    #[test]
    fn rejects_an_unknown_language() {
        let temp = Temp::new("language");
        let store = SettingsStore::new(&temp.0);
        fs::create_dir_all(&temp.0).unwrap();
        fs::write(store.path(), "language = 'fr'").unwrap();
        assert_eq!(store.load().unwrap_err().key, "error.settingsInvalid");
    }

    #[test]
    fn reports_a_broken_file_without_overwriting_it() {
        let temp = Temp::new("broken");
        let store = SettingsStore::new(&temp.0);
        fs::create_dir_all(&temp.0).unwrap();
        fs::write(store.path(), "hotkye = 'Alt+Space'").unwrap();
        assert_eq!(store.load().unwrap_err().key, "error.settingsInvalid");
        assert_eq!(
            fs::read_to_string(store.path()).unwrap(),
            "hotkye = 'Alt+Space'"
        );
    }
}
