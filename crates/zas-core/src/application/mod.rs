mod apps;
mod launcher;
mod translations;

pub use apps::{AppCatalog, InstalledApp};
pub use launcher::{ActionRunner, Launcher, Match, RunError, SearchSource};
pub use translations::translate;
