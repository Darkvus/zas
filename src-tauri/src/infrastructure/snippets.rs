//! What the placeholders of a snippet read from Windows: the clock and the clipboard.

use windows::Win32::System::SystemInformation::GetLocalTime;
use zas_core::application::{Clock, SnippetContext};
use zas_core::domain::LocalTime;

use super::clipboard;

pub struct Desktop;

fn local_time() -> LocalTime {
    // SAFETY: takes no input and returns the time by value.
    let now = unsafe { GetLocalTime() };
    LocalTime {
        year: now.wYear,
        month: u8::try_from(now.wMonth).unwrap_or(1),
        day: u8::try_from(now.wDay).unwrap_or(1),
        hour: u8::try_from(now.wHour).unwrap_or(0),
        minute: u8::try_from(now.wMinute).unwrap_or(0),
    }
}

impl Clock for Desktop {
    fn now(&self) -> LocalTime {
        local_time()
    }
}

impl SnippetContext for Desktop {
    fn now(&self) -> LocalTime {
        local_time()
    }

    fn clipboard(&self) -> Option<String> {
        clipboard::read_text()
    }
}
