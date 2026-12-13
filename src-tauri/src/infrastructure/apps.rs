//! Installed applications, read from the shell's `AppsFolder`. It holds both the
//! Start menu programs and the Store apps, under one id that can launch either.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
    ShellExecuteW, KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use zas_core::application::{ActionRunner, InstalledApp};
use zas_core::domain::Action;

use super::clipboard;

/// COM for the current thread, released when dropped.
pub(super) struct Com;

impl Com {
    pub(super) fn init() -> windows::core::Result<Self> {
        // SAFETY: paired with `CoUninitialize` in `drop`, on the same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: only constructed after a successful `CoInitializeEx`.
        unsafe { CoUninitialize() }
    }
}

pub fn installed_apps() -> windows::core::Result<Vec<InstalledApp>> {
    // Declared first so that it outlives every COM object below.
    let _com = Com::init()?;
    // SAFETY: COM is initialised and the out parameters outlive the calls.
    unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut apps = Vec::new();
        loop {
            let mut slot: [Option<IShellItem>; 1] = [None];
            items.Next(&mut slot, None)?;
            let Some(item) = slot[0].take() else {
                break;
            };
            let id = display_name(&item, SIGDN_PARENTRELATIVEPARSING);
            let name = display_name(&item, SIGDN_NORMALDISPLAY);
            match (id, name) {
                (Ok(id), Ok(name)) => apps.push(InstalledApp { id, name }),
                (Err(error), _) | (_, Err(error)) => {
                    eprintln!("Skipping an application that cannot be read: {error}");
                }
            }
        }
        Ok(apps)
    }
}

/// # Safety
/// COM must be initialised on the current thread.
unsafe fn display_name(item: &IShellItem, kind: SIGDN) -> windows::core::Result<String> {
    let raw = item.GetDisplayName(kind)?;
    let text = String::from_utf16_lossy(raw.as_wide());
    CoTaskMemFree(Some(raw.0 as *const _));
    Ok(text)
}

pub struct WindowsRunner;

impl ActionRunner for WindowsRunner {
    fn run(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::LaunchApp { app_id } => shell_open(&format!("shell:AppsFolder\\{app_id}")),
            // The scheme was checked when the script's output was read.
            Action::OpenUrl { url } => shell_open(url),
            Action::OpenPath { path } => shell_open(path),
            Action::Copy { text } => clipboard::copy_text(text),
            // Handled before it gets here: by the router that knows the commands, by
            // the app itself, or by the launcher when it only fills the search box.
            Action::RunScript { .. }
            | Action::Capture
            | Action::ClearClipboardHistory
            | Action::CaptureAfter { .. }
            | Action::CaptureAll
            | Action::Settings
            | Action::OpenHelp { .. }
            | Action::OpenProject { .. }
            | Action::StopProcess { .. }
            | Action::System(_)
            | Action::FocusWindow { .. }
            | Action::PasteText { .. }
            | Action::Complete { .. } => Err("that cannot be done from here".into()),
        }
    }
}

/// What double-clicking `target` in Explorer would do.
fn shell_open(target: &str) -> Result<(), String> {
    let _com = Com::init().map_err(|error| error.to_string())?;
    let target = HSTRING::from(target);
    // SAFETY: every string is null terminated and outlives the call.
    let outcome = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Documented contract: values above 32 mean success.
    match outcome.0 as usize {
        code if code > 32 => Ok(()),
        code => Err(format!("Windows error {code}")),
    }
}
