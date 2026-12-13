//! Opens a page of the wiki in the default browser, in the language in use.

use tauri::{AppHandle, Manager};
use zas_core::application::ActionRunner;
use zas_core::domain::{help_url, Action, Message};

use super::preferences::Preferences;
use super::view::MessageView;
use crate::infrastructure::apps::WindowsRunner;

/// `topic` is an id of `HELP_TOPICS`; the address is made here, from the table.
pub fn open(app: &AppHandle, topic: &str) -> Result<(), String> {
    let locale = app.state::<Preferences>().locale();
    let url = help_url(topic, locale).ok_or("that help page does not exist")?;
    WindowsRunner.run(&Action::OpenUrl { url })
}

/// What the UI asks for on F1: the id of a topic, never an address.
#[tauri::command]
pub fn open_help(app: AppHandle, topic: String) -> Result<(), MessageView> {
    open(&app, &topic).map_err(|reason| {
        MessageView::from(Message::new("error.runFailed").with("reason", reason))
    })?;
    super::window::hide(&app);
    Ok(())
}
