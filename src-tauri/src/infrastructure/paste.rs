//! Typing `Ctrl+V` into the window that had the focus before the launcher.

use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_CONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const VK_V: VIRTUAL_KEY = VIRTUAL_KEY(0x56);
/// How long to wait for another window to take the focus back.
const FOCUS_WAIT: Duration = Duration::from_millis(1000);
const POLL: Duration = Duration::from_millis(20);
/// Lets the window finish taking the focus before the keys arrive.
const SETTLE: Duration = Duration::from_millis(60);

/// Waits until a window of another program has the focus, then presses `Ctrl+V`.
/// If none does in a second, nothing is pressed: the text is on the clipboard and
/// a paste must never land in the launcher itself. Run it off the thread that
/// hides the launcher.
pub fn paste_when_focus_returns() -> Result<(), String> {
    let deadline = Instant::now() + FOCUS_WAIT;
    while !other_program_has_focus() {
        if Instant::now() >= deadline {
            return Err("no other window took the focus, so nothing was pasted".into());
        }
        thread::sleep(POLL);
    }
    thread::sleep(SETTLE);
    send_ctrl_v()
}

fn other_program_has_focus() -> bool {
    // SAFETY: both calls only read; the process id goes to a local.
    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return false;
        }
        let mut process = 0u32;
        GetWindowThreadProcessId(window, Some(&mut process));
        process != 0 && process != std::process::id()
    }
}

fn send_ctrl_v() -> Result<(), String> {
    let key = |code: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: code,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [
        key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, KEYBD_EVENT_FLAGS(0)),
        key(VK_V, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    // SAFETY: the array holds fully initialised keyboard events.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        // Windows refuses input into windows of programs that run as administrator.
        Err("Windows did not accept the keys".into())
    }
}
