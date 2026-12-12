//! The settings in use, shared by the hotkey, the tray and the UI.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use zas_core::domain::{Accent, Locale, Message};

use crate::infrastructure::settings::{Settings, SettingsStore};

pub struct Preferences {
    store: SettingsStore,
    /// The host's language tag, such as `es-ES`.
    system_language: Option<String>,
    current: Mutex<Settings>,
    load_problem: Option<Message>,
}

impl Preferences {
    /// A settings file that cannot be read leaves the defaults in use, and the
    /// reason is kept so the window can show it.
    pub fn load(store: SettingsStore) -> Self {
        let (settings, load_problem) = match store.load() {
            Ok(settings) => {
                let problem = accent_problem(&settings, store.path());
                (settings, problem)
            }
            Err(problem) => (Settings::default(), Some(problem)),
        };
        Self {
            store,
            system_language: sys_locale::get_locale(),
            current: Mutex::new(settings),
            load_problem,
        }
    }

    /// The accent colour, if one is set and can be read.
    pub fn accent(&self) -> Option<Accent> {
        self.lock().accent.as_deref().and_then(Accent::parse)
    }

    pub fn settings(&self) -> Settings {
        self.lock().clone()
    }

    pub fn locale(&self) -> Locale {
        self.lock()
            .language
            .resolve(self.system_language.as_deref())
    }

    pub fn load_problem(&self) -> Option<Message> {
        self.load_problem.clone()
    }

    pub fn path(&self) -> &Path {
        self.store.path()
    }

    /// Changes and saves the settings. Nothing changes if they cannot be saved.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<(), Message> {
        let mut current = self.lock();
        let mut wanted = current.clone();
        change(&mut wanted);
        self.store.save(&wanted)?;
        *current = wanted;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        // The settings are replaced as a whole.
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An accent that is not `#RRGGBB` is ignored; this tells the user why.
fn accent_problem(settings: &Settings, path: &Path) -> Option<Message> {
    let text = settings.accent.as_deref()?;
    Accent::parse(text).is_none().then(|| {
        Message::new("error.accentInvalid")
            .with("path", path.display())
            .with("value", text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreadable_accent_is_reported() {
        let path = Path::new("settings.toml");
        let mut settings = Settings::default();
        assert_eq!(accent_problem(&settings, path), None);
        settings.accent = Some("#12ab34".into());
        assert_eq!(accent_problem(&settings, path), None);
        settings.accent = Some("purple".into());
        let problem = accent_problem(&settings, path).unwrap();
        assert_eq!(problem.key, "error.accentInvalid");
    }
}
