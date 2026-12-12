//! How the windows look: what the UI is told, and the backdrop of the launcher.

use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Manager};
use zas_core::domain::Backdrop;

use super::preferences::Preferences;
use super::view::ThemeView;

const LAUNCHER: &str = "main";

pub fn view(preferences: &Preferences) -> ThemeView {
    let settings = preferences.settings();
    let accent = preferences.accent();
    ThemeView {
        theme: settings.theme.as_str(),
        accent: accent.map(|accent| accent.to_hex()),
        on_accent: accent.map(|accent| accent.readable_text().to_hex()),
        backdrop: settings.backdrop.as_str(),
    }
}

/// Puts the chosen backdrop behind the launcher. Windows that cannot draw it keep
/// the solid panel, so a failure is only logged.
pub fn apply_backdrop(app: &AppHandle) {
    let (Some(window), Some(preferences)) = (
        app.get_webview_window(LAUNCHER),
        app.try_state::<Preferences>(),
    ) else {
        return;
    };
    let effects = match preferences.settings().backdrop {
        Backdrop::Solid => None,
        Backdrop::Mica => Some(EffectsBuilder::new().effect(Effect::Mica).build()),
        Backdrop::Acrylic => Some(EffectsBuilder::new().effect(Effect::Acrylic).build()),
    };
    if let Err(error) = window.set_effects(effects) {
        eprintln!("Cannot set the backdrop: {error}");
    }
}
