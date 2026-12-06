//! Once a day, if the user asked for it, finds out whether a newer release exists.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager};
use zas_core::application::{check_for_update, UpdateNotice};
use zas_core::infrastructure::StdExecutor;

use super::preferences::Preferences;

const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Wakes the checker, as when the user turns the check on.
pub struct Checker(Sender<()>);

impl Checker {
    pub fn check_now(&self) {
        let _ = self.0.send(());
    }
}

/// Starts the thread that waits a day, or a nudge, and then checks if it is on.
pub fn start(app: &AppHandle, notice: Arc<UpdateNotice>) -> Checker {
    let (nudge, wake) = mpsc::channel();
    let app = app.clone();
    thread::spawn(move || loop {
        let enabled = app
            .try_state::<Preferences>()
            .is_some_and(|preferences| preferences.settings().check_updates);
        if enabled {
            match check_for_update(&StdExecutor) {
                Ok(found) => notice.set(found),
                Err(reason) => eprintln!("Cannot check for updates: {reason}"),
            }
        } else {
            notice.set(None);
        }
        match wake.recv_timeout(EVERY) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    });
    Checker(nudge)
}
