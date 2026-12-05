mod apps;
mod builtin;
mod launcher;
mod projects;
mod scripts;
mod translations;

pub use apps::{AppCatalog, InstalledApp};
pub use builtin::Builtin;
pub use launcher::{ActionRunner, Launcher, Match, Ran, RunError, SearchSource};
pub use projects::{ProjectCatalog, ProjectScanner, DEFAULT_ROOTS};
pub use scripts::{
    ActionRouter, CommandProblem, CommandSet, ExecError, Limits, RunEnd, RunSink, ScriptExecutor,
    ScriptSource, StreamKind,
};
pub use translations::translate;
