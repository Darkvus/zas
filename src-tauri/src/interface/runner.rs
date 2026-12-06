//! Runs what needs the app itself, and leaves the rest to Windows.

use tauri::AppHandle;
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
            Action::CaptureAfter { seconds } => {
                capture::start_after(&self.app, *seconds);
                Ok(())
            }
            Action::CaptureAll => {
                capture::capture_all(&self.app);
                Ok(())
            }
            Action::Settings => {
                settings_window::open(&self.app);
                Ok(())
            }
            Action::OpenProject { distro, path, tool } => {
                let spec = launch_spec(distro, path, *tool)?;
                StdExecutor.start(&spec)
            }
            Action::StopProcess { origin, pid } => {
                let spec = stop_spec(origin, *pid)?;
                StdExecutor.start(&spec)
            }
            other => self.windows.run(other),
        }
    }
}
