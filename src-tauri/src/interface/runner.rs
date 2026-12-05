//! Runs what needs the app itself, and leaves the rest to Windows.

use tauri::AppHandle;
use zas_core::application::ActionRunner;
use zas_core::domain::Action;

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
            Action::Settings => {
                settings_window::open(&self.app);
                Ok(())
            }
            other => self.windows.run(other),
        }
    }
}
