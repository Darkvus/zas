//! `snippets.toml`, next to the settings, read again every time the launcher opens.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use zas_core::application::SnippetSource;
use zas_core::infrastructure::{ensure_snippets_file, load_snippets};

use crate::infrastructure::snippets::Desktop;

const FILE_NAME: &str = "snippets.toml";

pub struct Snippets {
    file: PathBuf,
    source: Arc<SnippetSource>,
}

impl Snippets {
    /// Creates the file with an example when there is none, and reads it once, so
    /// that the first search already knows the snippets.
    pub fn load(directory: &Path) -> Self {
        let file = directory.join(FILE_NAME);
        if let Err(error) = ensure_snippets_file(&file) {
            eprintln!("Cannot create {}: {error}", file.display());
        }
        let source = Arc::new(SnippetSource::new(Arc::new(Desktop), file.clone()));
        source.replace(load_snippets(&file));
        Self { file, source }
    }

    pub fn source(&self) -> Arc<SnippetSource> {
        Arc::clone(&self.source)
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    /// Picks up edits made since the last time, without delaying the window.
    pub fn reload_in_background(&self) {
        let (file, source) = (self.file.clone(), Arc::clone(&self.source));
        thread::spawn(move || source.replace(load_snippets(&file)));
    }
}
