//! Reads the command folders: one folder per command, each with a `command.toml`.

use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::application::{CommandProblem, CommandSet};
use crate::domain::ScriptCommand;

const MANIFEST: &str = "command.toml";

/// Every command under `root`. A missing `root` is an empty set, and a folder that
/// cannot be used is reported without hiding the others.
pub fn load_commands(root: &Path) -> CommandSet {
    let mut set = CommandSet::default();
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return set,
        Err(error) => {
            set.problems.push(CommandProblem {
                folder: root.display().to_string(),
                detail: error.to_string(),
            });
            return set;
        }
    };
    let mut folders: Vec<_> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .collect();
    // The same order every time, so that a duplicate keyword always loses the same way.
    folders.sort_by_key(fs::DirEntry::file_name);

    let mut keywords: HashMap<String, String> = HashMap::new();
    for folder in folders {
        let id = folder.file_name().to_string_lossy().into_owned();
        let manifest = folder.path().join(MANIFEST);
        let text = match fs::read_to_string(&manifest) {
            Ok(text) => text,
            // Not a command: leave it alone.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                set.problems.push(CommandProblem {
                    folder: id,
                    detail: format!("cannot read {MANIFEST}: {error}"),
                });
                continue;
            }
        };
        let command =
            ScriptCommand::from_manifest(&id, &folder.path(), &text).and_then(|command| {
                if !folder.path().join(&command.run).is_file() {
                    return Err(format!("{} does not exist", command.run));
                }
                match keywords.get(&command.keyword) {
                    Some(owner) => Err(format!(
                        "keyword {} is already used by {owner}",
                        command.keyword
                    )),
                    None => Ok(command),
                }
            });
        match command {
            Ok(command) => {
                keywords.insert(command.keyword.clone(), id);
                set.commands.push(command);
            }
            Err(detail) => set.problems.push(CommandProblem { folder: id, detail }),
        }
    }
    set
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[cfg(unix)]
    use crate::application::{Limits, ScriptExecutor, ScriptSource, SearchSource};
    #[cfg(unix)]
    use crate::domain::{Action, EntryKind};
    #[cfg(unix)]
    use crate::infrastructure::StdExecutor;
    #[cfg(unix)]
    use std::sync::Arc;
    #[cfg(unix)]
    use std::time::Duration;

    /// A folder of commands, removed when the test ends.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("zas-cmds-{name}-{}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn command(&self, folder: &str, manifest: &str, script: Option<(&str, &str)>) {
            let dir = self.0.join(folder);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(MANIFEST), manifest).unwrap();
            if let Some((name, body)) = script {
                fs::write(dir.join(name), body).unwrap();
            }
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            if let Err(error) = fs::remove_dir_all(&self.0) {
                eprintln!("Could not remove {}: {error}", self.0.display());
            }
        }
    }

    #[test]
    fn a_missing_folder_is_an_empty_set() {
        let set = load_commands(Path::new("/zas/does/not/exist"));
        assert!(set.commands.is_empty() && set.problems.is_empty());
    }

    #[test]
    fn loads_commands_and_reports_each_broken_one() {
        let temp = Temp::new("load");
        temp.command("a-good", "keyword='one'\nrun='x.sh'", Some(("x.sh", "")));
        temp.command(
            "b-typo",
            "keyword='two'\nrun='x.sh'\nbogus=1",
            Some(("x.sh", "")),
        );
        temp.command("c-missing", "keyword='three'\nrun='gone.sh'", None);
        temp.command("d-dup", "keyword='ONE'\nrun='x.sh'", Some(("x.sh", "")));
        temp.command("e-good", "keyword='five'\nrun='x.sh'", Some(("x.sh", "")));
        fs::create_dir_all(temp.0.join("not-a-command")).unwrap();
        fs::write(temp.0.join("loose-file.txt"), "").unwrap();

        let set = load_commands(&temp.0);
        let ids: Vec<_> = set.commands.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["a-good", "e-good"]);
        let problems: Vec<_> = set
            .problems
            .iter()
            .map(|p| (p.folder.as_str(), p.detail.as_str()))
            .collect();
        assert_eq!(problems.len(), 3, "{problems:?}");
        assert!(problems[0].0 == "b-typo" && problems[0].1.contains("bogus"));
        assert_eq!(problems[1], ("c-missing", "gone.sh does not exist"));
        assert!(problems[2].0 == "d-dup" && problems[2].1.contains("a-good"));
    }

    #[cfg(unix)]
    fn source_over(temp: &Temp) -> ScriptSource {
        let source = ScriptSource::new(
            Arc::new(StdExecutor) as Arc<dyn ScriptExecutor>,
            Limits {
                timeout: Duration::from_secs(5),
                max_output: 4096,
            },
            Duration::ZERO,
        );
        source.replace(load_commands(&temp.0));
        source
    }

    /// The whole path, with a real shell script standing in for any script type.
    #[cfg(unix)]
    #[test]
    fn a_script_in_a_folder_answers_a_query() {
        let temp = Temp::new("e2e");
        temp.command(
            "echo",
            "keyword='echo'\nrun='echo.sh'",
            Some((
                "echo.sh",
                "printf '{\"version\":1,\"items\":[{\"title\":\"You said %s\",\"action\":{\"type\":\"copy\",\"value\":\"%s\"}}]}' \"$1\" \"$1\"",
            )),
        );
        let found = source_over(&temp).search("echo hello world");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].entry.title, "You said hello world");
        assert_eq!(
            found[0].entry.action,
            Action::Copy {
                text: "hello world".into()
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_crashing_script_shows_why() {
        let temp = Temp::new("crash");
        temp.command(
            "bad",
            "keyword='bad'\nrun='bad.sh'",
            Some(("bad.sh", "echo 'no token set' >&2\nexit 2")),
        );
        let found = source_over(&temp).search("bad x");
        assert_eq!(found[0].entry.kind, EntryKind::ScriptError);
        assert_eq!(
            found[0].entry.action,
            Action::Copy {
                text: "no token set".into()
            }
        );
    }
}
