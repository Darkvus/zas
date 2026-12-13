//! The settings window, and the commands it uses.

use std::process::Command;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt;
use zas_core::domain::{Accent, Backdrop, LanguagePreference, Message, ThemePreference};

use super::hotkey::Hotkey;
use super::preferences::Preferences;
use super::scripts::Commands;
use super::view::{MessageView, ThemeView, SETTINGS_CHANGED};
use super::{appearance, capture, tray};
use crate::infrastructure::editors;

const LABEL: &str = "settings";

/// Shows the window, creating it the first time.
pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Err(error) = window.show().and_then(|()| window.set_focus()) {
            eprintln!("Cannot show the settings: {error}");
        }
        return;
    }
    let app = app.clone();
    // Opening a window from the main thread can deadlock on Windows.
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title("Zas")
            .inner_size(520.0, 660.0)
            .min_inner_size(420.0, 480.0)
            .center()
            .build();
        if let Err(error) = built {
            eprintln!("Cannot open the settings: {error}");
        }
    });
}

#[derive(Debug, Serialize)]
pub struct EditorView {
    id: &'static str,
    name: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    hotkey: String,
    capture_hotkey: String,
    /// `system`, `en` or `es`.
    language: &'static str,
    autostart: bool,
    check_updates: bool,
    currency_rates: bool,
    theme: ThemeView,
    /// The accent as written in the file, even when it cannot be read.
    accent_text: Option<String>,
    /// The id chosen, or `auto`.
    editor: String,
    /// The ones installed, for the user to choose from.
    editors: Vec<EditorView>,
    /// What the hotkey needs the user to know, such as a shortcut in use.
    problem: Option<MessageView>,
}

fn view(app: &AppHandle) -> SettingsView {
    let settings = app.state::<Preferences>().settings();
    let status = app.state::<Hotkey>().status();
    SettingsView {
        hotkey: status.hotkey,
        capture_hotkey: settings.capture_hotkey,
        language: settings.language.as_str(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        check_updates: settings.check_updates,
        currency_rates: settings.currency_rates,
        theme: appearance::view(&app.state::<Preferences>()),
        accent_text: settings.accent,
        editor: settings.editor,
        editors: editors::detect()
            .into_iter()
            .map(|editor| EditorView {
                id: editor.id,
                name: editor.name,
            })
            .collect(),
        problem: status.problem.map(MessageView::from),
    }
}

fn announce(app: &AppHandle) {
    tray::refresh(app);
    if let Err(error) = app.emit(SETTINGS_CHANGED, ()) {
        eprintln!("Cannot tell the windows about the change: {error}");
    }
}

#[tauri::command]
pub fn settings(app: AppHandle) -> SettingsView {
    view(&app)
}

#[tauri::command]
pub fn set_capture_hotkey(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    shortcut: String,
) -> Result<SettingsView, MessageView> {
    capture::change(&app, &preferences, &shortcut)?;
    announce(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn set_language(app: AppHandle, language: String) -> Result<SettingsView, MessageView> {
    let language = LanguagePreference::parse(&language).ok_or_else(|| {
        MessageView::from(Message::new("error.unexpected").with("reason", language))
    })?;
    tray::set_language(&app, language);
    Ok(view(&app))
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<SettingsView, MessageView> {
    let manager = app.autolaunch();
    let changed = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    changed.map_err(|error| Message::new("error.unexpected").with("reason", error))?;
    announce(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn set_currency_rates(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    enabled: bool,
) -> Result<SettingsView, MessageView> {
    preferences.update(|settings| settings.currency_rates = enabled)?;
    // Turning it on fetches now; turning it off forgets the rates.
    if let Some(worker) = app.try_state::<super::currency::Worker>() {
        worker.refresh_now();
    }
    announce(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn set_check_updates(app: AppHandle, enabled: bool) -> Result<SettingsView, MessageView> {
    tray::set_check_updates(&app, enabled)?;
    Ok(view(&app))
}

#[tauri::command]
pub fn set_theme(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    theme: String,
) -> Result<SettingsView, MessageView> {
    let theme = ThemePreference::parse(&theme).ok_or_else(|| unexpected(theme))?;
    preferences.update(|settings| settings.theme = theme)?;
    announce(&app);
    Ok(view(&app))
}

/// An empty text takes the accent away.
#[tauri::command]
pub fn set_accent(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    accent: String,
) -> Result<SettingsView, MessageView> {
    let accent = if accent.is_empty() {
        None
    } else {
        let parsed = Accent::parse(&accent).ok_or_else(|| unexpected(accent))?;
        Some(parsed.to_hex())
    };
    preferences.update(|settings| settings.accent = accent)?;
    announce(&app);
    Ok(view(&app))
}

#[tauri::command]
pub fn set_backdrop(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    backdrop: String,
) -> Result<SettingsView, MessageView> {
    let backdrop = Backdrop::parse(&backdrop).ok_or_else(|| unexpected(backdrop))?;
    preferences.update(|settings| settings.backdrop = backdrop)?;
    appearance::apply_backdrop(&app);
    announce(&app);
    Ok(view(&app))
}

fn unexpected(reason: String) -> MessageView {
    Message::new("error.unexpected")
        .with("reason", reason)
        .into()
}

#[tauri::command]
pub fn open_commands_folder(commands: State<'_, Commands>) -> Result<(), MessageView> {
    explorer(commands.root())
}

/// Opens the commands in the chosen editor. Off the main thread: it waits for it.
#[tauri::command(async)]
pub fn edit_commands(
    commands: State<'_, Commands>,
    preferences: State<'_, Preferences>,
) -> Result<(), MessageView> {
    let editors = editors::detect();
    let chosen = preferences.settings().editor;
    let editor = editors::pick(&editors, &chosen).ok_or_else(|| {
        MessageView::from(
            Message::new("error.editorFailed")
                .with("editor", "-")
                .with("reason", "no editor"),
        )
    })?;
    editor.open(commands.root()).map_err(|reason| {
        MessageView::from(
            Message::new("error.editorFailed")
                .with("editor", editor.name)
                .with("reason", reason),
        )
    })
}

#[tauri::command]
pub fn set_editor(
    app: AppHandle,
    preferences: State<'_, Preferences>,
    editor: String,
) -> Result<SettingsView, MessageView> {
    preferences.update(|settings| settings.editor = editor)?;
    Ok(view(&app))
}

#[tauri::command]
pub fn open_settings_file(preferences: State<'_, Preferences>) -> Result<(), MessageView> {
    Command::new("notepad.exe")
        .arg(preferences.path())
        .spawn()
        .map(|_| ())
        .map_err(|error| Message::new("error.runFailed").with("reason", error).into())
}

/// Opens the page of Windows where `PrintScreen` can be taken away from the Snipping Tool.
#[tauri::command]
pub fn open_keyboard_settings() -> Result<(), MessageView> {
    Command::new("explorer.exe")
        .arg("ms-settings:easeofaccess-keyboard")
        .spawn()
        .map(|_| ())
        .map_err(|error| Message::new("error.runFailed").with("reason", error).into())
}

fn explorer(path: &std::path::Path) -> Result<(), MessageView> {
    Command::new("explorer.exe")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| Message::new("error.runFailed").with("reason", error).into())
}
