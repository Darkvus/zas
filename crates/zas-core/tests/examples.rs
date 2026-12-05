//! Runs the example commands for real. They need Python, PowerShell and WSL with
//! Ubuntu on Windows, so they only run when asked:
//!
//!     scripts/windows.sh test -p zas-core --test examples -- --ignored --nocapture

#![cfg(windows)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use zas_core::application::{Limits, ScriptExecutor, ScriptSource, SearchSource};
use zas_core::domain::{Action, EntryKind};
use zas_core::infrastructure::{load_commands, StdExecutor};

fn source() -> ScriptSource {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/commands");
    let set = load_commands(&root);
    assert!(set.problems.is_empty(), "{:?}", set.problems);
    let source = ScriptSource::new(
        Arc::new(StdExecutor) as Arc<dyn ScriptExecutor>,
        Limits {
            timeout: Duration::from_secs(15),
            max_output: Limits::DEFAULT.max_output,
        },
        Duration::ZERO,
    );
    source.replace(set);
    source
}

#[test]
#[ignore = "needs Python"]
fn python_gets_the_query_untouched() {
    let nasty = "a b & echo \"pwned\" | é ñ 日本 ^ % !x!";
    let found = source().search(&format!("hello {nasty}"));
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].entry.action, Action::Copy { text: nasty.into() });
    assert!(matches!(found[1].entry.action, Action::OpenUrl { .. }));
}

#[test]
#[ignore = "needs PowerShell"]
fn powershell_lists_processes() {
    let found = source().search("ps explorer");
    assert!(!found.is_empty());
    assert_eq!(found[0].entry.kind, EntryKind::Script, "{found:?}");
}

#[test]
#[ignore = "needs WSL"]
fn bash_in_wsl_lists_projects_for_a_query_and_for_none() {
    let source = source();
    let some = source.search("wp zas");
    assert!(!some.is_empty(), "{some:?}");
    assert!(
        matches!(&some[0].entry.action, Action::OpenPath { path } if path.starts_with("\\\\wsl.localhost\\"))
    );
    // An empty query is still passed to wsl.exe as an argument.
    let all = source.search("wp ");
    assert!(all.len() > some.len(), "{all:?}");
}

#[test]
#[ignore = "needs cmd"]
fn a_batch_file_runs_and_writes_the_query() {
    let note = format!("zas test {}", std::process::id());
    let source = source();
    let found = source.search(&format!("note {note}"));
    let Action::RunScript {
        command, argument, ..
    } = &found[0].entry.action
    else {
        panic!("{found:?}");
    };
    source.run(command, argument).unwrap();
    let file = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("zas-notes.txt");
    let mut text = String::new();
    for _ in 0..50 {
        text = std::fs::read_to_string(&file).unwrap_or_default();
        if text.contains(&note) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("{note:?} not in {text:?}");
}
