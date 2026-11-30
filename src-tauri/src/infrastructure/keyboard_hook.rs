//! A low-level keyboard hook that takes `Win+Space` before Windows uses it.
//!
//! It only looks at the space key and the state of the modifiers. Nothing about
//! the keyboard is stored or logged.
//!
//! Windows does not deliver the keys typed into elevated programs to a program
//! that is not elevated, so over those windows the system shortcut still applies.

use std::cell::RefCell;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HC_ACTION, KBDLLHOOKSTRUCT, MSG, PM_NOREMOVE, WH_KEYBOARD_LL, WM_KEYDOWN,
    WM_QUIT, WM_SYSKEYDOWN,
};
use zas_core::domain::{Modifiers, Verdict, WinSpace};

/// A key code that no program uses.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);
/// Marks the events this hook injects, so that it ignores them.
const OWN_EVENT: usize = 0x5A41_5321;

struct Context {
    keys: WinSpace,
    on_trigger: Box<dyn Fn()>,
}

thread_local! {
    /// Low-level hooks run on the thread that installed them.
    static CONTEXT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

/// The installed hook. Dropping it removes the hook.
pub struct KeyboardHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl KeyboardHook {
    /// `on_trigger` runs inside the hook: it must hand the work over and return.
    pub fn install(on_trigger: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (ready, installed) = mpsc::channel();
        let thread = thread::spawn(move || run(Box::new(on_trigger), &ready));
        let thread_id = installed
            .recv()
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        Ok(Self {
            thread_id,
            thread: Some(thread),
        })
    }
}

impl Drop for KeyboardHook {
    fn drop(&mut self) {
        // SAFETY: posts a message without pointers to a thread of this process.
        let asked = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Err(error) = asked {
            eprintln!("Cannot stop the keyboard hook: {error}");
            return;
        }
        if let Some(thread) = self.thread.take() {
            if thread.join().is_err() {
                eprintln!("The keyboard hook thread panicked");
            }
        }
    }
}

/// Installs the hook and serves it until the thread is asked to quit.
fn run(on_trigger: Box<dyn Fn()>, ready: &mpsc::Sender<windows::core::Result<u32>>) {
    CONTEXT.with_borrow_mut(|context| {
        *context = Some(Context {
            keys: WinSpace::default(),
            on_trigger,
        });
    });
    let mut message = MSG::default();
    // SAFETY: `hook` has the signature of a low-level keyboard procedure, and it
    // is removed on this same thread before the thread ends.
    unsafe {
        // Creates the message queue, so that `WM_QUIT` cannot be lost.
        let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
        let installed = GetModuleHandleW(None).and_then(|module| {
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), Some(module.into()), 0)
        });
        let handle = match installed {
            Ok(handle) => handle,
            Err(error) => {
                if ready.send(Err(error)).is_err() {
                    eprintln!("Nobody is waiting for the keyboard hook");
                }
                return;
            }
        };
        if ready.send(Ok(GetCurrentThreadId())).is_ok() {
            // The hook is called while this thread waits here.
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
        }
        if let Err(error) = UnhookWindowsHookEx(handle) {
            eprintln!("Cannot remove the keyboard hook: {error}");
        }
    }
}

unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for this hook type `lparam` points to a `KBDLLHOOKSTRUCT`.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if event.vkCode == u32::from(VK_SPACE.0) && event.dwExtraInfo != OWN_EVENT {
            let message = wparam.0 as u32;
            let pressed = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            if handle_space(pressed) {
                // A non-zero value keeps the event from everyone else.
                return LRESULT(1);
            }
        }
    }
    // SAFETY: passes on exactly what was received.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

/// Returns whether the event must be kept.
fn handle_space(pressed: bool) -> bool {
    CONTEXT.with_borrow_mut(|context| {
        let Some(context) = context else {
            return false;
        };
        match context.keys.on_space(pressed, current_modifiers()) {
            Verdict::Pass => false,
            Verdict::Swallow => true,
            Verdict::Trigger => {
                // Without another key in between, releasing Win opens the Start
                // menu. Sending input also lets this process take the focus.
                send_mask_key();
                (context.on_trigger)();
                true
            }
        }
    })
}

fn current_modifiers() -> Modifiers {
    // SAFETY: reads the keyboard state; the high bit means "down".
    let down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
    Modifiers {
        win: down(VK_LWIN) || down(VK_RWIN),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
    }
}

fn send_mask_key() {
    let event = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: MASK_KEY,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OWN_EVENT,
            },
        },
    };
    let inputs = [event(KEYBD_EVENT_FLAGS(0)), event(KEYEVENTF_KEYUP)];
    // SAFETY: the array holds fully initialised keyboard events.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        eprintln!("Windows did not accept the masking key");
    }
}
