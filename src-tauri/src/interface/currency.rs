//! Keeps the exchange rates current while `currency_rates` is on. The rates are
//! saved in the cache folder, so a restart does not ask again within a day.

use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Manager};
use zas_core::application::{refresh_rates, CurrencyRates, RateState};
use zas_core::infrastructure::{RateCache, StdExecutor};

use super::preferences::Preferences;

/// How often it looks again. A saved file younger than a day is used without
/// asking, so this only decides how soon a failed download is tried once more.
const EVERY: Duration = Duration::from_secs(60 * 60);

/// Wakes the thread, as when the user turns the setting on or off.
pub struct Worker(Sender<()>);

impl Worker {
    pub fn refresh_now(&self) {
        let _ = self.0.send(());
    }
}

fn cache_file(app: &AppHandle) -> PathBuf {
    let base = app
        .path()
        .cache_dir()
        .or_else(|_| app.path().config_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("Zas").join("ecb-rates.xml")
}

pub fn start(app: &AppHandle, rates: Arc<CurrencyRates>) -> Worker {
    let (nudge, wake) = mpsc::channel();
    let app = app.clone();
    thread::spawn(move || {
        let cache = RateCache::new(cache_file(&app));
        loop {
            let enabled = app
                .try_state::<Preferences>()
                .is_some_and(|preferences| preferences.settings().currency_rates);
            if enabled {
                if matches!(rates.get(), RateState::Off) {
                    rates.set(RateState::Loading);
                }
                if let Err(reason) = refresh_rates(&StdExecutor, &cache, &rates, SystemTime::now())
                {
                    eprintln!("Cannot get the exchange rates: {reason}");
                }
            } else {
                rates.set(RateState::Off);
            }
            match wake.recv_timeout(EVERY) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    Worker(nudge)
}
