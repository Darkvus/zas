//! The notification area icon.

use std::process::Command;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;
use zas_core::application::translate;
use zas_core::domain::{LanguagePreference, Locale, Message};

use super::capture;
use super::preferences::Preferences;
use super::scripts::Commands;
use super::settings_window;
use super::view::SETTINGS_CHANGED;
use super::window;

const TRAY: &str = "main";
const OPEN: &str = "open";
const SETTINGS: &str = "settings";
const COMMANDS: &str = "commands";
const HELP: &str = "help";
const CAPTURE: &str = "capture";
const CAPTURE_DELAY: &str = "capture-delay";
const CAPTURE_ALL: &str = "capture-all";
const AUTOSTART: &str = "autostart";
const CHECK_UPDATES: &str = "check-updates";
const QUIT: &str = "quit";
/// Followed by the value written in the settings file.
const LANGUAGE: &str = "language:";

pub fn create(app: &App) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Zas")
        .menu(&menu(app.handle())?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            SETTINGS => settings_window::open(app),
            COMMANDS => open_commands(app),
            HELP => {
                if let Err(error) = super::help::open(app, "home") {
                    eprintln!("Cannot open the help: {error}");
                }
            }
            CAPTURE => capture::start(app),
            CAPTURE_DELAY => capture::start_after(app, 5),
            CAPTURE_ALL => capture::capture_all(app),
            AUTOSTART => toggle_autostart(app),
            CHECK_UPDATES => {
                let wanted = !app.state::<Preferences>().settings().check_updates;
                if let Err(problem) = set_check_updates(app, wanted) {
                    eprintln!("{}", translate(Locale::En, &problem));
                }
            }
            QUIT => app.exit(0),
            id => {
                if let Some(language) = id
                    .strip_prefix(LANGUAGE)
                    .and_then(LanguagePreference::parse)
                {
                    set_language(app, language);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Builds the menu in the current language and with the current choices.
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let preferences = app.state::<Preferences>();
    let locale = preferences.locale();
    let chosen = preferences.settings().language;
    let text = |key| translate(locale, &Message::new(key));
    let item = |id, key| MenuItem::with_id(app, id, text(key), true, None::<&str>);
    let check = |id: String, label: String, on| {
        CheckMenuItem::with_id(app, id, label, true, on, None::<&str>)
    };
    let language = |preference: LanguagePreference, label: String| {
        let id = format!("{LANGUAGE}{}", preference.as_str());
        check(id, label, preference == chosen)
    };

    let system = language(LanguagePreference::System, text("tray.languageSystem"))?;
    // Each language is listed under its own name.
    let english = language(LanguagePreference::Fixed(Locale::En), "English".into())?;
    let spanish = language(LanguagePreference::Fixed(Locale::Es), "Español".into())?;
    let languages = Submenu::with_items(
        app,
        text("tray.language"),
        true,
        &[&system, &english, &spanish],
    )?;
    // Off unless the user ticks it.
    let autostart = check(
        AUTOSTART.into(),
        text("tray.autostart"),
        app.autolaunch().is_enabled().unwrap_or(false),
    )?;
    let updates = check(
        CHECK_UPDATES.into(),
        text("tray.checkUpdates"),
        app.state::<Preferences>().settings().check_updates,
    )?;
    Menu::with_items(
        app,
        &[
            &item(OPEN, "tray.open")?,
            &item(CAPTURE, "tray.capture")?,
            &item(CAPTURE_DELAY, "tray.captureDelay")?,
            &item(CAPTURE_ALL, "tray.captureAll")?,
            &item(SETTINGS, "tray.settings")?,
            &item(COMMANDS, "tray.commands")?,
            &item(HELP, "tray.help")?,
            &languages,
            &autostart,
            &updates,
            &item(QUIT, "tray.quit")?,
        ],
    )
}

/// Redraws the menu, so that ticks and labels match the settings.
pub(super) fn refresh(app: &AppHandle) {
    let redrawn = menu(app).and_then(|menu| match app.tray_by_id(TRAY) {
        Some(tray) => tray.set_menu(Some(menu)),
        None => Ok(()),
    });
    if let Err(error) = redrawn {
        eprintln!("Cannot update the menu: {error}");
    }
}

fn open_commands(app: &AppHandle) {
    let commands = app.state::<Commands>();
    if let Err(error) = Command::new("explorer.exe").arg(commands.root()).spawn() {
        eprintln!("Cannot open the commands folder: {error}");
    }
}

fn toggle_autostart(app: &AppHandle) {
    let manager = app.autolaunch();
    let wanted = !manager.is_enabled().unwrap_or(false);
    let changed = if wanted {
        manager.enable()
    } else {
        manager.disable()
    };
    if let Err(error) = changed {
        eprintln!("Cannot change the autostart setting: {error}");
    }
    refresh(app);
}

/// Turns the daily check on or off and saves the choice. Turning it on checks now.
pub(super) fn set_check_updates(app: &AppHandle, enabled: bool) -> Result<(), Message> {
    app.state::<Preferences>()
        .update(|settings| settings.check_updates = enabled)?;
    if let Some(checker) = app.try_state::<super::updates::Checker>() {
        checker.check_now();
    }
    refresh(app);
    if let Err(error) = app.emit(SETTINGS_CHANGED, ()) {
        eprintln!("Cannot tell the windows about the change: {error}");
    }
    Ok(())
}

pub(super) fn set_language(app: &AppHandle, language: LanguagePreference) {
    let preferences = app.state::<Preferences>();
    if let Err(problem) = preferences.update(|settings| settings.language = language) {
        eprintln!("{}", translate(Locale::En, &problem));
    }
    refresh(app);
    if let Err(error) = app.emit(SETTINGS_CHANGED, ()) {
        eprintln!("Cannot tell the window about the new language: {error}");
    }
}
