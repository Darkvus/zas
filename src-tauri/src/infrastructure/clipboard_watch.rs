//! Follows what is copied, to feed the clipboard history. Windows tells the app
//! when the clipboard changes, so nothing is polled.

use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
    OpenClipboard, RegisterClipboardFormatW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};
use zas_core::application::ClipboardHistory;

const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const CF_UNICODETEXT: u32 = 13;
/// Another program may hold the clipboard for a moment after it changes.
const TRIES: u32 = 8;
const WAIT: Duration = Duration::from_millis(25);

static HISTORY: OnceLock<Arc<ClipboardHistory>> = OnceLock::new();

/// Starts following the clipboard. A failure only costs the history.
pub fn start(history: Arc<ClipboardHistory>) {
    if HISTORY.set(history).is_err() {
        return;
    }
    thread::spawn(|| {
        if let Err(error) = run() {
            eprintln!("Cannot follow the clipboard: {error}");
        }
    });
}

fn run() -> windows::core::Result<()> {
    // SAFETY: a window class and a message-only window that this thread owns and
    // serves with the loop below, for as long as the program runs.
    unsafe {
        let instance = GetModuleHandleW(PCWSTR::null())?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: w!("ZasClipboardWatcher"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Zas clipboard"),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )?;
        AddClipboardFormatListener(window)?;
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_CLIPBOARDUPDATE {
        if let (Some(history), Some(text)) = (HISTORY.get(), read_text(window)) {
            history.push(&text);
        }
        return LRESULT(0);
    }
    // SAFETY: the arguments are the ones this procedure was called with.
    unsafe { DefWindowProcW(window, message, w, l) }
}

/// The text on the clipboard, unless the program that copied it asked not to be
/// remembered, as password managers do.
fn read_text(window: HWND) -> Option<String> {
    // SAFETY: the clipboard is opened and closed on this thread; the memory behind
    // the handle is locked only while it is read, and not read past its size.
    unsafe {
        if asked_not_to_keep() || IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
            return None;
        }
        let mut opened = false;
        for _ in 0..TRIES {
            if OpenClipboard(Some(window)).is_ok() {
                opened = true;
                break;
            }
            thread::sleep(WAIT);
        }
        if !opened {
            return None;
        }
        let text = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
            let global = windows::Win32::Foundation::HGLOBAL(handle.0);
            let pointer = GlobalLock(global).cast::<u16>();
            if pointer.is_null() {
                return None;
            }
            let units = GlobalSize(global) / 2;
            let slice = std::slice::from_raw_parts(pointer, units);
            let end = slice.iter().position(|&u| u == 0).unwrap_or(slice.len());
            let text = String::from_utf16_lossy(&slice[..end]);
            let _ = GlobalUnlock(global);
            Some(text)
        })();
        let _ = CloseClipboard();
        text
    }
}

/// Password managers mark what they copy with these formats.
fn asked_not_to_keep() -> bool {
    // SAFETY: the names are constant and null terminated.
    unsafe {
        [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
        ]
        .into_iter()
        .any(|name| {
            let format = RegisterClipboardFormatW(name);
            format != 0 && IsClipboardFormatAvailable(format).is_ok()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::clipboard::copy_text;

    /// Needs a desktop and changes the real clipboard, so it runs on request:
    /// `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs a desktop and changes the clipboard"]
    fn what_is_copied_reaches_the_history() {
        let history = Arc::new(ClipboardHistory::default());
        start(Arc::clone(&history));
        thread::sleep(Duration::from_millis(500));
        copy_text("zas clipboard watcher test").unwrap();
        for _ in 0..40 {
            if history.recent().first().map(String::as_str) == Some("zas clipboard watcher test") {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("the copy never arrived: {:?}", history.recent());
    }
}
