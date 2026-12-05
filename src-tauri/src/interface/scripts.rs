//! The folder of script commands, read again every time the launcher opens, and the
//! output of the commands that run in it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use zas_core::application::{Limits, RunSink, ScriptExecutor, ScriptSource, StreamKind};
use zas_core::domain::Message;
use zas_core::infrastructure::{load_commands, StdExecutor};

use super::view::MessageView;

/// Pause in typing before a script is started, so that fast typing starts one
/// process and not one for every letter.
const DEBOUNCE: Duration = Duration::from_millis(120);

pub struct Commands {
    root: PathBuf,
    source: Arc<ScriptSource>,
}

impl Commands {
    /// Reads the folder once, so that the first search already knows the commands.
    pub fn load(directory: &Path, app: &AppHandle) -> Self {
        let root = directory.join("commands");
        if let Err(error) = fs::create_dir_all(&root) {
            eprintln!("Cannot create {}: {error}", root.display());
        }
        let executor: Arc<dyn ScriptExecutor> = Arc::new(StdExecutor);
        let source = Arc::new(ScriptSource::new(executor, Limits::DEFAULT, DEBOUNCE));
        source.replace(load_commands(&root));
        source.show_output_in(Arc::new(EmitSink { app: app.clone() }));
        Self { root, source }
    }

    pub fn source(&self) -> Arc<ScriptSource> {
        Arc::clone(&self.source)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn cancel_run(&self) {
        self.source.cancel_run();
    }

    pub fn is_running(&self) -> bool {
        self.source.is_running()
    }

    /// Picks up commands added or edited since the last time, without delaying
    /// the window.
    pub fn reload_in_background(&self) {
        let (root, source) = (self.root.clone(), Arc::clone(&self.source));
        thread::spawn(move || source.replace(load_commands(&root)));
    }
}

const STARTED: &str = "run-started";
const OUTPUT: &str = "run-output";
const FINISHED: &str = "run-finished";

#[derive(Serialize, Clone)]
struct Started<'a> {
    id: u64,
    name: &'a str,
}

#[derive(Serialize, Clone)]
struct Output<'a> {
    id: u64,
    stream: &'static str,
    text: &'a str,
}

#[derive(Serialize, Clone)]
struct Finished {
    id: u64,
    ok: bool,
    message: MessageView,
}

/// Tells the window what a command prints, as it prints it.
struct EmitSink {
    app: AppHandle,
}

impl EmitSink {
    fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Err(error) = self.app.emit(event, payload) {
            eprintln!("Cannot send {event} to the window: {error}");
        }
    }
}

impl RunSink for EmitSink {
    fn started(&self, run: u64, name: &str) {
        self.emit(STARTED, Started { id: run, name });
    }

    fn output(&self, run: u64, stream: StreamKind, text: &str) {
        let stream = match stream {
            StreamKind::Out => "out",
            StreamKind::Err => "err",
        };
        self.emit(
            OUTPUT,
            Output {
                id: run,
                stream,
                text,
            },
        );
    }

    fn finished(&self, run: u64, ok: bool, message: Message) {
        self.emit(
            FINISHED,
            Finished {
                id: run,
                ok,
                message: message.into(),
            },
        );
    }
}
