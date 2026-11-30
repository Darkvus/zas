use tauri::{AppHandle, State};
use zas_core::application::Launcher;
use zas_core::domain::ResultId;

use super::hotkey::Hotkey;
use super::preferences::Preferences;
use super::view::{kind_name, MessageView, ResultView, StatusView};
use super::window;

const MAX_RESULTS: usize = 8;

#[tauri::command]
pub fn search(launcher: State<'_, Launcher>, query: String) -> Vec<ResultView> {
    launcher
        .search(&query, MAX_RESULTS)
        .into_iter()
        .map(|entry| ResultView {
            id: entry.id.0,
            title: entry.title,
            kind: kind_name(entry.kind),
        })
        .collect()
}

#[tauri::command]
pub fn run(app: AppHandle, launcher: State<'_, Launcher>, id: String) -> Result<(), MessageView> {
    // Run before hiding: the new program may only take the focus while we hold it.
    launcher
        .run(&ResultId(id))
        .map_err(|error| error.message())?;
    window::hide(&app);
    Ok(())
}

#[tauri::command]
pub fn hide(app: AppHandle) {
    window::hide(&app);
}

#[tauri::command]
pub fn status(hotkey: State<'_, Hotkey>, preferences: State<'_, Preferences>) -> StatusView {
    view_of(&hotkey, &preferences)
}

#[tauri::command]
pub fn set_hotkey(
    app: AppHandle,
    hotkey: State<'_, Hotkey>,
    preferences: State<'_, Preferences>,
    shortcut: String,
) -> Result<StatusView, MessageView> {
    hotkey.change(&app, &preferences, shortcut.trim())?;
    Ok(view_of(&hotkey, &preferences))
}

fn view_of(hotkey: &Hotkey, preferences: &Preferences) -> StatusView {
    let status = hotkey.status();
    StatusView {
        hotkey: status.hotkey,
        problem: status.problem.map(MessageView::from),
        locale: preferences.locale().tag(),
    }
}
