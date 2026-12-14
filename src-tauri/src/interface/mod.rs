//! Everything the user touches: commands for the UI, hotkey, tray and window.

mod appearance;
mod capture;
mod commands;
mod currency;
mod help;
mod hotkey;
mod icons;
mod preferences;
mod runner;
mod scripts;
mod settings_window;
mod snippets;
mod tray;
mod updates;
mod view;
mod window;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, DeviceEventFilter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use zas_core::application::{
    windows_projects, ActionRouter, AppCatalog, Builtin, Calculator, ClipboardHistory,
    ClipboardSource, ConvertSource, CurrencyRates, EmojiSource, FileSource, HelpSource, Launcher,
    PortSource, Previewer, ProjectCatalog, ProjectScanner, SystemSource, UpdateNotice,
    UpdateSource, Usage, WebSource, WindowSource, DEFAULT_ROOTS, DEFAULT_WINDOWS_ROOTS,
};
use zas_core::infrastructure::{find_git_folders, StdExecutor, StdFiles};

use crate::infrastructure::apps::installed_apps;
use crate::infrastructure::clipboard_watch;
use crate::infrastructure::open_windows;
use crate::infrastructure::settings::SettingsStore;
use crate::infrastructure::snippets::Desktop;
use preferences::Preferences;

/// How often the list of applications is read again.
const APP_SCAN_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// How often the projects and their git state is read again.
const PROJECT_SCAN_INTERVAL: Duration = Duration::from_secs(2 * 60);

pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        // Otherwise the window library reads raw input while the launcher has the
        // focus, and Windows then skips our keyboard hook: `Win+Space` would open
        // the launcher but not close it.
        .device_event_filter(DeviceEventFilter::Always)
        // Must be registered first, so a second launch exits before doing anything.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(hotkey::plugin())
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::app_icon,
            commands::run,
            commands::hide,
            commands::status,
            commands::set_hotkey,
            commands::preview,
            commands::set_preview,
            commands::cancel_run,
            help::open_help,
            settings_window::settings,
            settings_window::set_capture_hotkey,
            settings_window::set_language,
            settings_window::set_autostart,
            settings_window::set_check_updates,
            settings_window::set_currency_rates,
            settings_window::open_commands_folder,
            settings_window::edit_commands,
            settings_window::set_editor,
            settings_window::set_theme,
            settings_window::set_accent,
            settings_window::set_backdrop,
            settings_window::open_settings_file,
            capture::take_screenshot,
            capture::capture_show,
            capture::capture_close,
            capture::capture_windows,
            capture::copy_image,
            capture::save_image,
            capture::copy_text,
            capture::reveal_image,
            settings_window::open_keyboard_settings,
        ])
        .setup(|app| {
            let directory = app.path().config_dir()?.join("Zas");
            let catalog = Arc::new(AppCatalog::default());
            scan_apps_in_background(Arc::clone(&catalog));
            let preferences = Preferences::load(SettingsStore::new(&directory));
            let projects = Arc::new(ProjectCatalog::default());
            scan_projects_in_background(Arc::clone(&projects), app.handle().clone());
            let commands = scripts::Commands::load(&directory, app.handle());
            let scripts = commands.source();
            let snippets = snippets::Snippets::load(&directory);
            let builtin = Arc::new(Builtin::new(
                commands.root().to_path_buf(),
                snippets.file().to_path_buf(),
            ));
            let quick_links: Vec<_> = preferences
                .settings()
                .quick_links
                .into_iter()
                .map(Into::into)
                .collect();
            let usage = Arc::new(Usage::open(directory.join("usage.json")));
            let history = Arc::new(ClipboardHistory::default());
            if preferences.settings().clipboard_history {
                clipboard_watch::start(Arc::clone(&history));
            }
            app.manage(Arc::clone(&history));
            let notice = Arc::new(UpdateNotice::default());
            app.manage(updates::start(app.handle(), Arc::clone(&notice)));
            let rates = Arc::new(CurrencyRates::default());
            app.manage(currency::start(app.handle(), Arc::clone(&rates)));
            app.manage(
                Launcher::new(
                    vec![
                        Arc::new(Calculator),
                        Arc::new(ConvertSource::new(Arc::new(Desktop), rates)),
                        Arc::new(EmojiSource::bundled()),
                        Arc::new(HelpSource),
                        catalog,
                        projects,
                        Arc::new(PortSource::new(Arc::new(StdExecutor))),
                        Arc::new(FileSource::new(Arc::new(StdExecutor))),
                        Arc::new(WebSource::new(quick_links)),
                        Arc::new(SystemSource::default()),
                        Arc::new(WindowSource::new(Arc::new(open_windows::Desktop))),
                        Arc::new(ClipboardSource::new(Arc::clone(&history))),
                        Arc::clone(&scripts) as _,
                        snippets.source(),
                        builtin,
                        Arc::new(UpdateSource::new(notice)),
                    ],
                    Box::new(ActionRouter::new(
                        scripts,
                        Box::new(runner::AppRunner::new(app.handle().clone())),
                    )),
                )
                .with_usage(usage),
            );
            app.manage(Previewer::new(Arc::new(StdExecutor), Arc::new(StdFiles)));
            app.manage(commands);
            app.manage(snippets);
            app.manage(icons::Icons::default());

            let hotkey = hotkey::Hotkey::start(app.handle(), &preferences);
            app.manage(capture::Capture::new(
                &preferences.settings().capture_hotkey,
            ));
            capture::register(app.handle());
            app.manage(preferences);
            appearance::apply_backdrop(app.handle());
            window::disable_transitions(app.handle());
            // The settings exist now: the first check, if the user turned it on.
            if let Some(checker) = app.try_state::<updates::Checker>() {
                checker.check_now();
            }
            if let Some(worker) = app.try_state::<currency::Worker>() {
                worker.refresh_now();
            }
            app.manage(hotkey);
            tray::create(app)?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // The screenshot window stays until the user is done with it.
            WindowEvent::CloseRequested { api, .. } if window.label() == "capture" => {
                api.prevent_close();
                capture::finish(window.app_handle());
            }
            _ if window.label() != "main" => {}
            // A problem stays on screen until it is solved or dismissed with Esc.
            WindowEvent::Focused(false)
                if !needs_attention(window.app_handle())
                    && !command_running(window.app_handle()) =>
            {
                window::hide(window.app_handle())
            }
            // Alt+F4 hides the launcher; "Quit" in the tray ends it.
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::hide(window.app_handle());
            }
            _ => {}
        })
        .build(tauri::generate_context!())?
        .run(|app, event| {
            // The window cannot be shown reliably before the event loop is running.
            if matches!(event, RunEvent::Ready) && needs_attention(app) {
                window::show(app);
            }
        });
    Ok(())
}

/// A command that shows its output keeps the window until it ends or is stopped.
fn command_running(app: &AppHandle) -> bool {
    app.try_state::<scripts::Commands>()
        .is_some_and(|commands| commands.is_running())
}

fn needs_attention(app: &AppHandle) -> bool {
    app.try_state::<hotkey::Hotkey>()
        .is_some_and(|hotkey| hotkey.status().problem.is_some())
}

fn scan_apps_in_background(catalog: Arc<AppCatalog>) {
    thread::spawn(move || loop {
        match installed_apps() {
            Ok(apps) => catalog.replace(apps),
            // The previous list stays in use until a scan succeeds.
            Err(error) => eprintln!("Cannot list the installed applications: {error}"),
        }
        thread::sleep(APP_SCAN_INTERVAL);
    });
}

/// Reads the projects of Windows and of every WSL distribution now and then. The
/// roots are read from the settings each time, so a change applies without a
/// restart. Where WSL is not installed only the Windows projects are listed.
fn scan_projects_in_background(catalog: Arc<ProjectCatalog>, app: AppHandle) {
    thread::spawn(move || loop {
        let settings = app
            .try_state::<Preferences>()
            .map(|preferences| preferences.settings());
        // Until the settings are loaded, which only takes a moment.
        let (roots, windows_roots) = settings.map_or_else(
            || {
                (
                    DEFAULT_ROOTS.map(String::from).into(),
                    DEFAULT_WINDOWS_ROOTS.map(String::from).into(),
                )
            },
            |s| (s.project_roots, s.windows_project_roots),
        );
        let mut found = windows_projects(&StdExecutor, &find_git_folders(&windows_roots));
        match ProjectScanner::new(&StdExecutor).scan_all(&roots) {
            Ok(wsl) => found.extend(wsl),
            Err(error) => eprintln!("Cannot look for WSL projects: {error:?}"),
        }
        catalog.replace(found);
        thread::sleep(PROJECT_SCAN_INTERVAL);
    });
}
