//! The global shortcut that opens and closes the launcher.

use std::sync::{Mutex, MutexGuard, PoisonError};

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use zas_core::domain::{is_win_space, Message};

use super::capture::{self, Capture};
use super::preferences::Preferences;
use super::window;
use crate::infrastructure::keyboard_hook::KeyboardHook;

#[derive(Debug, Clone)]
pub struct Status {
    pub hotkey: String,
    /// Why the shortcut or the settings need the user's attention.
    pub problem: Option<Message>,
}

struct Active {
    status: Status,
    /// Present while the shortcut is one that only a keyboard hook can take.
    hook: Option<KeyboardHook>,
}

pub struct Hotkey {
    active: Mutex<Active>,
}

pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            let is_capture = app
                .try_state::<Capture>()
                .is_some_and(|capture| capture.is_hotkey(shortcut));
            if is_capture {
                capture::start(app);
            } else {
                window::toggle(app);
            }
        })
        .build()
}

impl Hotkey {
    /// Registers the configured shortcut. Problems do not stop the app: they are
    /// kept in the status so the window can show them.
    pub fn start(app: &AppHandle, preferences: &Preferences) -> Self {
        let shortcut = preferences.settings().hotkey;
        let (hook, register_problem) = match register(app, &shortcut) {
            Ok(hook) => (hook, None),
            Err(problem) => (None, Some(problem)),
        };
        Self {
            active: Mutex::new(Active {
                status: Status {
                    hotkey: shortcut,
                    problem: register_problem.or_else(|| preferences.load_problem()),
                },
                hook,
            }),
        }
    }

    pub fn status(&self) -> Status {
        self.lock().status.clone()
    }

    /// Switches to another shortcut and saves it. On failure the previous one
    /// keeps working.
    pub fn change(
        &self,
        app: &AppHandle,
        preferences: &Preferences,
        shortcut: &str,
    ) -> Result<(), Message> {
        let mut active = self.lock();
        // Check first, so a typo does not unregister anything.
        validate(shortcut)?;
        app.global_shortcut()
            .unregister_all()
            .map_err(|error| Message::new("error.unexpected").with("reason", error))?;
        active.hook = None;
        // `unregister_all` also took the screenshot shortcut.
        capture::register(app);
        match register(app, shortcut) {
            Ok(hook) => active.hook = hook,
            Err(problem) => {
                match register(app, &active.status.hotkey) {
                    Ok(hook) => active.hook = hook,
                    Err(restore) => active.status.problem = Some(restore),
                }
                return Err(problem);
            }
        }
        active.status = Status {
            hotkey: shortcut.into(),
            problem: None,
        };
        preferences.update(|settings| settings.hotkey = shortcut.into())
    }

    fn lock(&self) -> MutexGuard<'_, Active> {
        // Every field stays usable even if a holder panicked.
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn validate(shortcut: &str) -> Result<(), Message> {
    if is_win_space(shortcut) {
        return Ok(());
    }
    shortcut.parse::<Shortcut>().map(|_| ()).map_err(|error| {
        eprintln!("Cannot parse the shortcut {shortcut:?}: {error}");
        Message::new("error.hotkeyInvalid").with("shortcut", shortcut)
    })
}

fn register(app: &AppHandle, shortcut: &str) -> Result<Option<KeyboardHook>, Message> {
    let unavailable = |reason: String| {
        eprintln!("Cannot register {shortcut}: {reason}");
        Message::new("error.hotkeyUnavailable").with("shortcut", shortcut)
    };
    if is_win_space(shortcut) {
        let app = app.clone();
        return KeyboardHook::install(move || {
            let handle = app.clone();
            // Posted to the main thread, so the hook returns at once.
            if let Err(error) = app.run_on_main_thread(move || window::toggle(&handle)) {
                eprintln!("Cannot open the launcher: {error}");
            }
        })
        .map(Some)
        .map_err(unavailable);
    }
    app.global_shortcut()
        .register(shortcut)
        .map(|()| None)
        .map_err(|error| unavailable(error.to_string()))
}
