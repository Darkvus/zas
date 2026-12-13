use tauri::ipc::Response;
use tauri::{AppHandle, State};
use zas_core::application::{Launcher, Previewer};
use zas_core::domain::{Action, Message, ResultId};

use super::hotkey::Hotkey;
use super::icons::Icons;
use super::preferences::Preferences;
use super::scripts::Commands;
use super::view::{kind_name, MessageView, PreviewView, RanView, ResultView, StatusView};
use super::window;

/// The list scrolls, so this only keeps a broad query from sending everything.
const MAX_RESULTS: usize = 20;

/// Off the main thread: a script may take up to two seconds to answer.
#[tauri::command(async)]
pub fn search(launcher: State<'_, Launcher>, query: String) -> Vec<ResultView> {
    launcher
        .search(&query, MAX_RESULTS)
        .into_iter()
        .map(|entry| ResultView {
            id: entry.id.0,
            title: entry.title,
            subtitle: entry.subtitle,
            reason: entry.reason.map(MessageView::from),
            hint: entry.hint.map(MessageView::from),
            badge: entry.badge,
            icon: match entry.action {
                Action::LaunchApp { app_id } => Some(app_id),
                _ => None,
            },
            kind: kind_name(entry.kind),
        })
        .collect()
}

/// The picture of an application's icon, cached: reading it from the shell is slow.
/// Off the main thread, and the UI only asks for the ones it shows.
#[tauri::command(async)]
pub fn app_icon(icons: State<'_, Icons>, id: String) -> Result<Response, MessageView> {
    icons.get(&id).map(Response::new).map_err(|reason| {
        Message::new("error.unexpected")
            .with("reason", reason)
            .into()
    })
}

#[tauri::command]
pub fn run(
    app: AppHandle,
    launcher: State<'_, Launcher>,
    id: String,
    choice: Option<usize>,
) -> Result<RanView, MessageView> {
    // Run before hiding: the new program may only take the focus while we hold it.
    let ran = launcher
        .run(&ResultId(id), choice.unwrap_or(0))
        .map_err(|error| error.message())?;
    // A command that shows its output needs the window to show it in.
    if !ran.keep_open {
        window::hide(&app);
    }
    Ok(RanView {
        complete: ran.complete,
        notice: ran.notice.map(MessageView::from),
    })
}

/// What the preview pane shows for a result of the latest search, which the UI names
/// by its id. Off the main thread: git and WSL take a moment.
#[tauri::command(async)]
pub fn preview(
    launcher: State<'_, Launcher>,
    previewer: State<'_, Previewer>,
    preferences: State<'_, Preferences>,
    id: String,
) -> Option<PreviewView> {
    if !preferences.settings().preview {
        return None;
    }
    let (kind, action) = launcher.target(&ResultId(id))?;
    previewer.preview(kind, &action).map(PreviewView::from)
}

#[tauri::command]
pub fn set_preview(
    hotkey: State<'_, Hotkey>,
    preferences: State<'_, Preferences>,
    enabled: bool,
) -> Result<StatusView, MessageView> {
    preferences.update(|settings| settings.preview = enabled)?;
    Ok(view_of(&hotkey, &preferences))
}

#[tauri::command]
pub fn cancel_run(commands: State<'_, Commands>) {
    commands.cancel_run();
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
        theme: super::appearance::view(preferences),
        hotkey: status.hotkey,
        problem: status.problem.map(MessageView::from),
        locale: preferences.locale().tag(),
        preview: preferences.settings().preview,
    }
}
