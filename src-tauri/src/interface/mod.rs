//! Everything the user touches: commands for the UI, hotkey, tray and window.

mod commands;
mod hotkey;
mod preferences;
mod tray;
mod view;
mod window;

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, DeviceEventFilter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use zas_core::application::{AppCatalog, Launcher};

use crate::infrastructure::apps::{installed_apps, WindowsRunner};
use crate::infrastructure::settings::SettingsStore;
use preferences::Preferences;

/// How often the list of applications is read again.
const APP_SCAN_INTERVAL: Duration = Duration::from_secs(10 * 60);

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
            commands::run,
            commands::hide,
            commands::status,
            commands::set_hotkey,
        ])
        .setup(|app| {
            let directory = app.path().config_dir()?.join("Zas");
            let catalog = Arc::new(AppCatalog::default());
            scan_apps_in_background(Arc::clone(&catalog));
            app.manage(Launcher::new(vec![catalog], Box::new(WindowsRunner)));

            let preferences = Preferences::load(SettingsStore::new(&directory));
            let hotkey = hotkey::Hotkey::start(app.handle(), &preferences);
            app.manage(preferences);
            app.manage(hotkey);
            tray::create(app)?;
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // A problem stays on screen until it is solved or dismissed with Esc.
            WindowEvent::Focused(false) if !needs_attention(window.app_handle()) => {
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
