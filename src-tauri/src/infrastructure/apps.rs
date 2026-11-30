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

/// COM for the current thread, released when dropped.
struct Com;

impl Com {
    fn init() -> windows::core::Result<Self> {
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
            Action::LaunchApp { app_id } => launch(app_id),
        }
    }
}

fn launch(app_id: &str) -> Result<(), String> {
    let _com = Com::init().map_err(|error| error.to_string())?;
    let target = HSTRING::from(format!("shell:AppsFolder\\{app_id}"));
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
