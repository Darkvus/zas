//! Icons read once and kept.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use crate::infrastructure::icons::app_icon;

#[derive(Default)]
pub struct Icons {
    cache: Mutex<HashMap<String, Vec<u8>>>,
}

impl Icons {
    pub fn get(&self, app_id: &str) -> Result<Vec<u8>, String> {
        if let Some(found) = self.lock().get(app_id) {
            return Ok(found.clone());
        }
        // Not under the lock: the shell may take a while.
        let icon = app_icon(app_id)?;
        self.lock().insert(app_id.into(), icon.clone());
        Ok(icon)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Vec<u8>>> {
        // Entries are only ever added whole.
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
