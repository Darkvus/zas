//! The screenshot. A picture of the screen is taken first, and only then a window
//! that shows it is opened, so the window is never part of the picture.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use std::{fs, io};

use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};
use windows::Win32::System::SystemInformation::GetLocalTime;
use zas_core::domain::Message;

use super::view::MessageView;
use super::window;
use crate::infrastructure::clipboard;
use crate::infrastructure::screen::{self, Frame};

const LABEL: &str = "capture";
/// Tells the window that there is a new picture to fetch.
const READY_EVENT: &str = "capture-ready";
/// How long the launcher needs to disappear from the screen.
const LAUNCHER_FADE: Duration = Duration::from_millis(90);
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

pub struct Capture {
    shortcut: Mutex<Option<Shortcut>>,
    frame: Mutex<Option<Frame>>,
    /// The windows under the picture, relative to its corner, top first.
    windows: Mutex<Vec<screen::Placed>>,
    /// A screenshot is under way: another one waits for it to end.
    busy: AtomicBool,
}

impl Capture {
    /// `shortcut` is the text from the settings; empty turns the screenshot off.
    pub fn new(shortcut: &str) -> Self {
        let parsed = parse(shortcut)
            .map_err(|()| eprintln!("Cannot parse the screenshot shortcut {shortcut:?}"))
            .unwrap_or(None);
        Self {
            shortcut: Mutex::new(parsed),
            frame: Mutex::new(None),
            windows: Mutex::new(Vec::new()),
            busy: AtomicBool::new(false),
        }
    }

    pub fn is_hotkey(&self, shortcut: &Shortcut) -> bool {
        self.shortcut() == Some(*shortcut)
    }

    fn shortcut(&self) -> Option<Shortcut> {
        *self.shortcut.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn frame(&self) -> MutexGuard<'_, Option<Frame>> {
        // The picture is replaced as a whole.
        self.frame.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Empty means no shortcut.
fn parse(text: &str) -> Result<Option<Shortcut>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<Shortcut>().map(Some).map_err(|_| ())
}

/// Switches the screenshot shortcut and saves it. On failure the previous one
/// keeps working.
pub fn change(
    app: &AppHandle,
    preferences: &super::preferences::Preferences,
    text: &str,
) -> Result<(), Message> {
    let text = text.trim();
    let wanted =
        parse(text).map_err(|()| Message::new("error.hotkeyInvalid").with("shortcut", text))?;
    let capture = app.state::<Capture>();
    let previous = capture.shortcut();
    let shortcuts = app.global_shortcut();
    if let Some(old) = previous {
        // Not registered when it could not be taken at start-up.
        let _ = shortcuts.unregister(old);
    }
    if let Some(new) = wanted {
        if let Err(error) = shortcuts.register(new) {
            eprintln!("Cannot register the screenshot shortcut {new}: {error}");
            if let Some(old) = previous {
                let _ = shortcuts.register(old);
            }
            return Err(Message::new("error.hotkeyUnavailable").with("shortcut", text));
        }
    }
    *capture
        .shortcut
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = wanted;
    preferences.update(|settings| settings.capture_hotkey = text.into())
}

/// Registers the screenshot shortcut. A failure only costs the shortcut: the tray
/// menu still takes screenshots.
pub fn register(app: &AppHandle) {
    let Some(capture) = app.try_state::<Capture>() else {
        return;
    };
    if let Some(shortcut) = capture.shortcut() {
        if let Err(error) = app.global_shortcut().register(shortcut) {
            eprintln!("Cannot register the screenshot shortcut {shortcut}: {error}");
        }
    }
}

/// Takes the picture and opens the window. Does nothing while one is open.
pub fn start(app: &AppHandle) {
    start_after(app, 0);
}

/// The same, after waiting `seconds`: time to open a menu that closes when Zas does
/// anything. The launcher is out of the way during the wait.
pub fn start_after(app: &AppHandle, seconds: u32) {
    let Some(capture) = app.try_state::<Capture>() else {
        return;
    };
    if capture.busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let fading = hide_launcher(app);
    let app = app.clone();
    // Opening a window from the main thread can deadlock on Windows.
    thread::spawn(move || {
        if seconds > 0 {
            thread::sleep(Duration::from_secs(u64::from(seconds)));
        } else if fading {
            thread::sleep(LAUNCHER_FADE);
        }
        if let Err(reason) = grab_and_open(&app) {
            eprintln!("Cannot take a screenshot: {reason}");
            finish(&app);
        }
    });
}

/// Takes the launcher off the screen and says whether it was on it. Called before
/// the thread of a picture starts: a command hides the launcher as soon as it
/// returns, so the thread would find it closed and not wait for it to go.
fn hide_launcher(app: &AppHandle) -> bool {
    let open = window::is_open(app);
    if open {
        window::hide(app);
    }
    open
}

fn grab_and_open(app: &AppHandle) -> Result<(), String> {
    let cursor = app.cursor_position().map_err(|error| error.to_string())?;
    let monitor = match app
        .monitor_from_point(cursor.x, cursor.y)
        .map_err(|error| error.to_string())?
    {
        Some(monitor) => monitor,
        None => app
            .primary_monitor()
            .map_err(|error| error.to_string())?
            .ok_or("there is no screen")?,
    };
    let (origin, size) = (*monitor.position(), *monitor.size());
    let frame = screen::capture(origin.x, origin.y, size.width, size.height)?;
    let windows = screen::visible_windows()
        .into_iter()
        .filter_map(|w| {
            // Relative to the picture, and cut to it.
            let (left, top) = ((w.x - origin.x).max(0), (w.y - origin.y).max(0));
            let right = (w.x - origin.x + w.width).min(i32::try_from(size.width).ok()?);
            let bottom = (w.y - origin.y + w.height).min(i32::try_from(size.height).ok()?);
            (right - left > 8 && bottom - top > 8).then_some(screen::Placed {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            })
        })
        .collect();
    let state = app.state::<Capture>();
    *state.frame() = Some(frame);
    *state.windows.lock().unwrap_or_else(PoisonError::into_inner) = windows;

    let overlay = overlay(app).map_err(|error| error.to_string())?;
    overlay
        .set_position(PhysicalPosition::new(origin.x, origin.y))
        .and_then(|()| overlay.set_size(PhysicalSize::new(size.width, size.height)))
        .and_then(|()| overlay.emit(READY_EVENT, ()))
        .map_err(|error| error.to_string())
}

fn overlay(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Ok(window);
    }
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Zas screenshot")
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .focused(false)
        .build()
}

/// Ends the screenshot: hides the window and forgets the picture.
pub fn finish(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        if let Err(error) = window.hide() {
            eprintln!("Cannot hide the screenshot window: {error}");
        }
    }
    if let Some(capture) = app.try_state::<Capture>() {
        *capture.frame() = None;
        capture.busy.store(false, Ordering::SeqCst);
    }
}

/// The picture: its width and height as two little-endian numbers, then its pixels
/// as rows of RGBA. Raw bytes, because a picture is too large for JSON.
#[tauri::command]
pub fn take_screenshot(capture: State<'_, Capture>) -> Result<Response, MessageView> {
    let frame = capture.frame().take().ok_or_else(|| {
        MessageView::from(Message::new("error.captureFailed").with("reason", "no picture"))
    })?;
    let mut bytes = Vec::with_capacity(8 + frame.rgba.len());
    bytes.extend(frame.width.to_le_bytes());
    bytes.extend(frame.height.to_le_bytes());
    bytes.extend(frame.rgba);
    Ok(Response::new(bytes))
}

/// Where the windows were in the picture: `[x, y, width, height]` each, top first.
#[tauri::command]
pub fn capture_windows(capture: State<'_, Capture>) -> Vec<[i32; 4]> {
    capture
        .windows
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|w| [w.x, w.y, w.width, w.height])
        .collect()
}

/// Copies a picture of every screen to the clipboard. There is no window to edit
/// it: screens have different scales, so one canvas would not fit them all.
pub fn capture_all(app: &AppHandle) {
    let fading = hide_launcher(app);
    thread::spawn(move || {
        if fading {
            thread::sleep(LAUNCHER_FADE);
        }
        let (x, y, width, height) = screen::virtual_screen();
        let result = screen::capture(x, y, width, height)
            .and_then(|frame| clipboard::copy_image(frame.width, frame.height, &frame.rgba));
        if let Err(reason) = result {
            eprintln!("Cannot capture all screens: {reason}");
        }
    });
}

/// The window has drawn the picture: only now is it shown.
#[tauri::command]
pub fn capture_show(app: AppHandle) -> Result<(), MessageView> {
    let window = app.get_webview_window(LABEL).ok_or_else(|| {
        MessageView::from(Message::new("error.captureFailed").with("reason", "no window"))
    })?;
    window
        .show()
        .and_then(|()| window.set_focus())
        .map_err(|error| {
            Message::new("error.captureFailed")
                .with("reason", error)
                .into()
        })
}

#[tauri::command]
pub fn capture_close(app: AppHandle) {
    finish(&app);
}

/// Pixels as rows of RGBA, with the size in the headers `width` and `height`.
#[tauri::command]
pub fn copy_image(request: Request<'_>) -> Result<(), MessageView> {
    let failed =
        |reason: String| MessageView::from(Message::new("error.copyFailed").with("reason", reason));
    let InvokeBody::Raw(pixels) = request.body() else {
        return Err(failed("no picture".into()));
    };
    let number = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u32>().ok())
            .ok_or_else(|| failed(format!("no {name}")))
    };
    clipboard::copy_image(number("width")?, number("height")?, pixels).map_err(failed)
}

/// Text for the clipboard, such as the path of a picture that was saved.
#[tauri::command]
pub fn copy_text(text: String) -> Result<(), MessageView> {
    clipboard::copy_text(&text).map_err(|reason| {
        Message::new("error.copyFailed")
            .with("reason", reason)
            .into()
    })
}

/// Shows a saved picture in Explorer. Only files inside `Pictures\Zas`.
#[tauri::command]
pub fn reveal_image(app: AppHandle, path: String) -> Result<(), MessageView> {
    use std::os::windows::process::CommandExt;
    let failed =
        |reason: String| MessageView::from(Message::new("error.runFailed").with("reason", reason));
    let folder = app
        .path()
        .picture_dir()
        .map_err(|error| failed(error.to_string()))?
        .join("Zas");
    let file = fs::canonicalize(&path).map_err(|error| failed(error.to_string()))?;
    let folder = fs::canonicalize(&folder).map_err(|error| failed(error.to_string()))?;
    if file.parent() != Some(folder.as_path()) || path.contains('"') {
        return Err(failed("that file is not one of the screenshots".into()));
    }
    // Explorer reads `/select,` and the path as one argument, with the quotes in it.
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(|_| ())
        .map_err(|error| failed(error.to_string()))
}

/// A PNG file. Saved in `Pictures\Zas`; returns where.
#[tauri::command]
pub fn save_image(app: AppHandle, request: Request<'_>) -> Result<String, MessageView> {
    let failed =
        |reason: String| MessageView::from(Message::new("error.saveFailed").with("reason", reason));
    let InvokeBody::Raw(png) = request.body() else {
        return Err(failed("no picture".into()));
    };
    if !png.starts_with(&PNG_SIGNATURE) {
        return Err(failed("not a PNG picture".into()));
    }
    let folder = app
        .path()
        .picture_dir()
        .map_err(|error| failed(error.to_string()))?
        .join("Zas");
    let path = write_new(&folder, png).map_err(|error| failed(error.to_string()))?;
    Ok(path.display().to_string())
}

/// Never replaces a file: a second picture in the same second gets a number.
fn write_new(folder: &std::path::Path, bytes: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    // SAFETY: the call has no input and returns the time by value.
    let now = unsafe { GetLocalTime() };
    let stamp = format!(
        "Zas {:04}-{:02}-{:02} {:02}.{:02}.{:02}",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
    );
    for number in 1.. {
        let name = if number == 1 {
            format!("{stamp}.png")
        } else {
            format!("{stamp} ({number}).png")
        };
        let path = folder.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                io::Write::write_all(&mut file, bytes)?;
                return Ok(path);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    unreachable!("the loop only ends by returning")
}
