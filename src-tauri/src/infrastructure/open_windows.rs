//! The windows that are open, and bringing one to the front.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, IsIconic, IsWindowVisible, SetForegroundWindow,
    ShowWindow, GA_ROOT, GWL_EXSTYLE, SW_RESTORE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};
use zas_core::application::{OpenWindow, WindowList};

pub struct Desktop;

impl WindowList for Desktop {
    fn windows(&self) -> Vec<OpenWindow> {
        list()
    }
}

/// Windows a person would call windows: visible, titled, not cloaked (other
/// virtual desktops, hidden Store apps) and not a tool tip or a palette.
/// Minimised ones are included.
pub fn list() -> Vec<OpenWindow> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the vector passed below, alive during `EnumWindows`.
        let found = unsafe { &mut *(found.0 as *mut Vec<OpenWindow>) };
        if let Some(open) = describe(window) {
            found.push(open);
        }
        true.into()
    }
    let mut found: Vec<OpenWindow> = Vec::new();
    // SAFETY: the callback only runs during the call and the vector outlives it.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn describe(window: HWND) -> Option<OpenWindow> {
    // SAFETY: the handle comes from the enumeration; buffers match their sizes.
    unsafe {
        if !IsWindowVisible(window).as_bool() || GetWindowTextLengthW(window) == 0 {
            return None;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0 {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(window, &mut class);
        let class = String::from_utf16_lossy(&class[..usize::try_from(n).unwrap_or(0)]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        let mut title = vec![0u16; 512];
        let n = GetWindowTextW(window, &mut title);
        let title = String::from_utf16_lossy(&title[..usize::try_from(n).unwrap_or(0)]);
        // Zas itself is not a destination.
        if title.is_empty() || class.starts_with("Zas") || title == "Zas" {
            return None;
        }
        Some(OpenWindow {
            handle: window.0 as i64,
            title,
        })
    }
}

/// Brings the window to the front, restoring it if it is minimised. A handle
/// that is not one of the windows listed now is refused, so the UI cannot aim
/// at anything else.
pub fn focus(handle: i64) -> Result<(), String> {
    if !list().iter().any(|w| w.handle == handle) {
        return Err("that window is gone".into());
    }
    let window = HWND(handle as *mut _);
    // SAFETY: the handle was just seen in the enumeration; a stale one only
    // makes the calls fail.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        // Windows only lets the foreground process change the foreground; a tap
        // on Alt counts as the input that allows it.
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        if !SetForegroundWindow(window).as_bool() {
            return Err("Windows would not bring it to the front".into());
        }
    }
    Ok(())
}

/// The window in front, for tests.
#[allow(dead_code)]
pub fn foreground() -> i64 {
    // SAFETY: no arguments.
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT).0 as i64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a desktop with at least one other window.
    #[test]
    #[ignore = "needs a real desktop"]
    fn lists_windows_with_titles() {
        let windows = list();
        assert!(!windows.is_empty());
        assert!(windows.iter().all(|w| !w.title.is_empty()));
    }

    /// Opens Notepad, finds it in the list and brings it to the front.
    #[test]
    #[ignore = "opens a window on the real desktop"]
    fn brings_a_window_to_the_front() {
        let mut child = std::process::Command::new("notepad.exe").spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let found = list()
            .into_iter()
            .find(|w| w.title.contains("Notepad") || w.title.contains("Bloc de notas"));
        let outcome = found.as_ref().map(|w| focus(w.handle));
        std::thread::sleep(std::time::Duration::from_millis(300));
        let front = foreground();
        let _ = child.kill();
        let _ = child.wait();
        let window = found.expect("notepad is listed");
        assert_eq!(outcome, Some(Ok(())));
        assert_eq!(front, window.handle);
    }

    #[test]
    fn refuses_a_handle_that_is_not_a_window() {
        assert!(focus(0x7FFF_FFF0).is_err());
    }
}
