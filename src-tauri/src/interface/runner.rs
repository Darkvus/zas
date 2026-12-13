//! Runs what needs the app itself, and leaves the rest to Windows.

use tauri::{AppHandle, Manager};
use zas_core::application::ActionRunner;
use zas_core::application::ScriptExecutor;
use zas_core::domain::{launch_spec, stop_spec, Action};
use zas_core::infrastructure::StdExecutor;

use super::{capture, settings_window};
use crate::infrastructure::apps::WindowsRunner;

pub struct AppRunner {
    app: AppHandle,
    windows: WindowsRunner,
}

impl AppRunner {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            windows: WindowsRunner,
        }
    }
}

impl ActionRunner for AppRunner {
    fn run(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::Capture => {
                capture::start(&self.app);
                Ok(())
            }
            Action::ClearClipboardHistory => {
                if let Some(history) = self
                    .app
                    .try_state::<std::sync::Arc<zas_core::application::ClipboardHistory>>()
                {
                    history.clear();
                }
                Ok(())
            }
            Action::CaptureAfter { seconds } => {
                capture::start_after(&self.app, *seconds);
                Ok(())
            }
            Action::CaptureAll => {
                capture::capture_all(&self.app);
                Ok(())
            }
            Action::OpenHelp { topic } => super::help::open(&self.app, topic),
            Action::Settings => {
                settings_window::open(&self.app);
                Ok(())
            }
            Action::OpenProject { origin, path, tool } => {
                let spec = launch_spec(origin, path, *tool)?;
                StdExecutor.start(&spec)
            }
            Action::PasteText { text } => {
                crate::infrastructure::clipboard::copy_text(text)?;
                // The launcher hides once this returns; the keys go to what is behind it.
                std::thread::spawn(|| {
                    if let Err(error) = crate::infrastructure::paste::paste_when_focus_returns() {
                        eprintln!("Cannot paste: {error}");
                    }
                });
                Ok(())
            }
            Action::FocusWindow { handle } => crate::infrastructure::open_windows::focus(*handle),
            Action::System(command) => StdExecutor.start(&command.spec()),
            Action::StopProcess { origin, pid } => {
                let spec = stop_spec(origin, *pid)?;
                StdExecutor.start(&spec)
            }
            other => self.windows.run(other),
        }
    }
}
