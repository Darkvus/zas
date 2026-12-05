//! The text editors installed, to edit the commands with.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What the settings file says to use the first editor found.
pub const AUTO: &str = "auto";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether it opens a whole folder; the others open files.
    pub folders: bool,
    program: PathBuf,
}

/// In the order that `auto` prefers them.
struct Known {
    id: &'static str,
    name: &'static str,
    folders: bool,
    /// Names looked up on the `PATH`.
    commands: &'static [&'static str],
    /// Where it installs when it is not on the `PATH`, below these folders.
    installed: &'static [(&'static str, &'static str)],
}

const KNOWN: &[Known] = &[
    Known {
        id: "code",
        name: "Visual Studio Code",
        folders: true,
        commands: &["code"],
        installed: &[("LOCALAPPDATA", "Programs\\Microsoft VS Code\\bin\\code.cmd")],
    },
    Known {
        id: "cursor",
        name: "Cursor",
        folders: true,
        commands: &["cursor"],
        installed: &[(
            "LOCALAPPDATA",
            "Programs\\cursor\\resources\\app\\bin\\cursor.cmd",
        )],
    },
    Known {
        id: "sublime",
        name: "Sublime Text",
        folders: true,
        commands: &["subl"],
        installed: &[("ProgramFiles", "Sublime Text\\subl.exe")],
    },
    Known {
        id: "notepad++",
        name: "Notepad++",
        folders: false,
        commands: &["notepad++"],
        installed: &[
            ("ProgramFiles", "Notepad++\\notepad++.exe"),
            ("ProgramFiles(x86)", "Notepad++\\notepad++.exe"),
        ],
    },
];

/// Every code editor found. Notepad only when there is none: it cannot open a
/// folder and is a poor way to edit scripts, but it is always there.
pub fn detect() -> Vec<Editor> {
    let mut found: Vec<Editor> = KNOWN
        .iter()
        .filter_map(|known| {
            let program = known
                .commands
                .iter()
                .find_map(|name| on_path(name))
                .or_else(|| {
                    known.installed.iter().find_map(|(variable, rest)| {
                        let path = PathBuf::from(env::var_os(variable)?).join(rest);
                        path.is_file().then_some(path)
                    })
                })?;
            Some(Editor {
                id: known.id,
                name: known.name,
                folders: known.folders,
                program,
            })
        })
        .collect();
    if found.is_empty() {
        found.push(Editor {
            id: "notepad",
            name: "Notepad",
            folders: false,
            program: "notepad.exe".into(),
        });
    }
    found
}

/// The chosen editor, or the first one when the choice is `auto` or gone.
pub fn pick<'a>(editors: &'a [Editor], chosen: &str) -> Option<&'a Editor> {
    editors
        .iter()
        .find(|editor| editor.id == chosen)
        .or_else(|| editors.first())
}

fn on_path(name: &str) -> Option<PathBuf> {
    let extensions = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    let extensions: Vec<&str> = extensions.split(';').filter(|e| !e.is_empty()).collect();
    env::split_paths(&env::var_os("PATH")?).find_map(|directory| {
        extensions.iter().find_map(|extension| {
            let path = directory.join(format!("{name}{extension}"));
            path.is_file().then_some(path)
        })
    })
}

impl Editor {
    /// Opens the folder, or for an editor of files, the commands' manifests in it.
    pub fn open(&self, folder: &Path) -> Result<(), String> {
        let targets = if self.folders {
            vec![folder.to_path_buf()]
        } else {
            manifests(folder)
        };
        if targets.is_empty() {
            return Err("there are no commands to edit yet".into());
        }
        use std::os::windows::process::CommandExt;
        let is_script = self
            .program
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        let mut command;
        if is_script {
            // A script has to go through `cmd`, with its own quoting.
            let mut line = format!("/C \"\"{}\"", self.program.display());
            for target in &targets {
                line.push_str(&format!(" \"{}\"", target.display()));
            }
            line.push('"');
            command = Command::new("cmd");
            command.raw_arg(line);
            // Only the `cmd` that runs a script needs hiding. A window-less launch
            // makes the Notepad of Windows 11 lose the files it is given.
            command.creation_flags(0x0800_0000);
        } else {
            command = Command::new(&self.program);
            // Quoted even without spaces: the Notepad of Windows 11 cannot find the
            // files otherwise.
            for target in &targets {
                command.raw_arg(format!("\"{}\"", target.display()));
            }
        }
        if !self.folders {
            // Notepad on Windows 11 hands over to another process and can report a
            // failure code although it opened; it is enough that it started.
            return command
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string());
        }
        let status = command.status().map_err(|error| error.to_string())?;
        status
            .success()
            .then_some(())
            .ok_or_else(|| format!("{} did not start", self.name))
    }
}

/// What a command is made of, such as `command.toml` and its script.
const TEXT: &[&str] = &[
    "toml", "py", "ps1", "bat", "cmd", "sh", "js", "mjs", "ts", "rb", "lua", "pl", "php", "json",
    "md", "txt",
];
/// An editor of files gets this many at most.
const MAX_FILES: usize = 40;

/// The text files of each command, one folder down.
fn manifests(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut directories: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    directories.sort();
    let mut found = Vec::new();
    for directory in directories {
        let Ok(files) = std::fs::read_dir(directory) else {
            continue;
        };
        let mut files: Vec<PathBuf> = files
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.is_file()
                    && path.extension().is_some_and(|extension| {
                        TEXT.iter().any(|text| extension.eq_ignore_ascii_case(text))
                    })
            })
            .collect();
        files.sort();
        found.extend(files);
    }
    found.truncate(MAX_FILES);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(id: &'static str) -> Editor {
        Editor {
            id,
            name: id,
            folders: true,
            program: id.into(),
        }
    }

    #[test]
    fn picks_the_chosen_editor_or_the_first() {
        let editors = [editor("code"), editor("notepad")];
        assert_eq!(pick(&editors, "notepad").map(|e| e.id), Some("notepad"));
        assert_eq!(pick(&editors, AUTO).map(|e| e.id), Some("code"));
        // An editor that was uninstalled falls back instead of failing.
        assert_eq!(pick(&editors, "cursor").map(|e| e.id), Some("code"));
        assert_eq!(pick(&[], AUTO), None);
    }

    #[test]
    fn there_is_always_an_editor() {
        assert!(!detect().is_empty());
    }

    #[test]
    fn an_editor_of_files_gets_the_manifest_and_the_script_of_each_command() {
        let root = std::env::temp_dir().join(format!("zas-editors-{}", std::process::id()));
        let command = root.join("hello");
        std::fs::create_dir_all(&command).unwrap();
        for name in ["command.toml", "main.py", "logo.png"] {
            std::fs::write(command.join(name), "x").unwrap();
        }
        let found = manifests(&root);
        std::fs::remove_dir_all(&root).unwrap();
        let names: Vec<_> = found
            .iter()
            .filter_map(|path| path.file_name()?.to_str())
            .collect();
        assert_eq!(names, ["command.toml", "main.py"]);
    }
}
