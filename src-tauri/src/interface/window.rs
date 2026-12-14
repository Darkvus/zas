//! The launcher window: created once, then shown and hidden.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::core::BOOL;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};

use super::scripts::Commands;

const LABEL: &str = "main";
/// Logical size of the window with a full list of results. Centring on the full
/// height keeps the input in the same place while the list grows downwards.
const WIDTH: f64 = 680.0;
const FULL_HEIGHT: f64 = 480.0;
/// Tells the UI to start afresh.
const SHOWN_EVENT: &str = "launcher-shown";

/// Makes Windows show and hide the launcher at once. With its fade, a screenshot
/// taken right after hiding it still has it in the picture.
pub fn disable_transitions(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let Ok(handle) = window.hwnd() else {
        return;
    };
    let disabled = BOOL::from(true);
    // SAFETY: the handle is that of a live window, and the value is as large as
    // the size passed with it.
    let set = unsafe {
        DwmSetWindowAttribute(
            HWND(handle.0),
            DWMWA_TRANSITIONS_FORCEDISABLED,
            (&disabled as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        )
    };
    if let Err(error) = set {
        eprintln!("Cannot turn off the window transitions: {error}");
    }
}

pub fn toggle(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let in_use = window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false);
    if in_use {
        hide(app);
    } else {
        show(app);
    }
}

/// Whether the launcher is on screen.
pub fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .is_some_and(|window| window.is_visible().unwrap_or(false))
}

pub fn show(app: &AppHandle) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // Showing in the wrong place is better than not showing at all.
    if let Err(error) = centre_on_cursor_monitor(&window) {
        eprintln!("Cannot position the window: {error}");
    }
    // Commands added since the last time are there by the first keystroke.
    if let Some(commands) = app.try_state::<Commands>() {
        commands.reload_in_background();
    }
    if let Some(snippets) = app.try_state::<super::snippets::Snippets>() {
        snippets.reload_in_background();
    }
    let shown = window
        .emit(SHOWN_EVENT, ())
        .and_then(|()| window.show())
        .and_then(|()| window.set_focus());
    if let Err(error) = shown {
        eprintln!("Cannot show the window: {error}");
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Err(error) = window.hide() {
            eprintln!("Cannot hide the window: {error}");
        }
    }
}

fn centre_on_cursor_monitor(window: &WebviewWindow) -> tauri::Result<()> {
    let cursor = window.cursor_position()?;
    let monitor = match window.monitor_from_point(cursor.x, cursor.y)? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let origin = monitor.position();
    let size = monitor.size();
    let x = f64::from(origin.x) + (f64::from(size.width) - WIDTH * scale) / 2.0;
    let y = f64::from(origin.y) + (f64::from(size.height) - FULL_HEIGHT * scale) / 2.0;
    window.set_position(PhysicalPosition::new(x, y))
}
