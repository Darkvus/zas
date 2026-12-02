//! Script commands: what a command folder declares, how its process is started and
//! how its output is read. Nothing here touches the disk or starts a process.

use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use super::{normalize, Action};

/// The only version of the output protocol so far.
pub const PROTOCOL_VERSION: u32 = 1;
/// More items than this would not fit the list anyway.
const MAX_ITEMS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runtime {
    Windows,
    /// `None` is the default distribution.
    Wsl {
        distro: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// The script prints results, and `Enter` runs the one that is selected.
    Filter,
    /// `Enter` runs the script with the rest of the query and shows nothing.
    Run,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptCommand {
    /// The name of its folder.
    pub id: String,
    pub name: String,
    /// Normalised: lower case, no accents, no spaces.
    pub keyword: String,
    pub description: Option<String>,
    pub mode: Mode,
    /// For `Mode::Run`: show what the script prints in the launcher.
    pub show_output: bool,
    pub runtime: Runtime,
    pub dir: PathBuf,
    /// The script, relative to `dir`.
    pub run: String,
    /// The program that reads the script and its leading arguments. Empty when the
    /// script is an executable of its own.
    interpreter: Vec<String>,
}

/// A process to start. The program and each argument stay separate, so nothing the
/// user types is ever parsed by a shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    name: Option<String>,
    keyword: String,
    description: Option<String>,
    #[serde(default = "Manifest::default_mode")]
    mode: Mode,
    #[serde(default = "Manifest::default_show_output")]
    show_output: bool,
    #[serde(default = "Manifest::default_runtime")]
    runtime: String,
    run: String,
    command: Option<Vec<String>>,
}

impl Manifest {
    fn default_mode() -> Mode {
        Mode::Filter
    }

    fn default_show_output() -> bool {
        true
    }

    fn default_runtime() -> String {
        "windows".into()
    }
}

impl ScriptCommand {
    /// Reads `command.toml`. The error is a sentence for the person who wrote it.
    pub fn from_manifest(id: &str, dir: &Path, text: &str) -> Result<Self, String> {
        let manifest: Manifest =
            toml::from_str(text).map_err(|error| error.message().to_string())?;

        let keyword = manifest.keyword.trim();
        if keyword.is_empty() || keyword.chars().any(char::is_whitespace) {
            return Err("keyword must be one word".into());
        }
        let run = manifest.run.trim().to_string();
        check_script_path(&run)?;
        let runtime = parse_runtime(manifest.runtime.trim())?;
        let interpreter = match manifest.command {
            Some(command)
                if command.iter().all(|part| !part.trim().is_empty()) && !command.is_empty() =>
            {
                command
            }
            Some(_) => return Err("command must list a program and its arguments".into()),
            None => interpreter_for(&runtime, &run)?,
        };
        let name = manifest
            .name
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| id.to_string());
        Ok(Self {
            id: id.into(),
            name,
            keyword: normalize(keyword),
            description: manifest.description.filter(|text| !text.trim().is_empty()),
            mode: manifest.mode,
            show_output: manifest.show_output,
            runtime,
            dir: dir.to_path_buf(),
            run,
            interpreter,
        })
    }

    /// The process that runs the script with the query as its one argument.
    pub fn process(&self, argument: &str) -> ProcessSpec {
        let script = self.run.clone();
        match &self.runtime {
            Runtime::Windows => {
                let (program, mut args) = match self.interpreter.split_first() {
                    Some((program, rest)) => {
                        let mut args = rest.to_vec();
                        args.push(script);
                        (program.clone(), args)
                    }
                    None => (
                        self.dir.join(&script).to_string_lossy().into_owned(),
                        vec![],
                    ),
                };
                args.push(argument.into());
                ProcessSpec {
                    program,
                    args,
                    cwd: self.dir.clone(),
                }
            }
            Runtime::Wsl { distro } => {
                let mut args = Vec::new();
                if let Some(distro) = distro {
                    args.extend(["--distribution".into(), distro.clone()]);
                }
                // `--cd` takes the Windows folder; `--exec` skips the shell.
                args.extend([
                    "--cd".into(),
                    self.dir.to_string_lossy().into_owned(),
                    "--exec".into(),
                ]);
                if self.interpreter.is_empty() {
                    args.push(format!("./{script}"));
                } else {
                    args.extend(self.interpreter.iter().cloned());
                    args.push(script);
                }
                args.push(argument.into());
                ProcessSpec {
                    program: "wsl.exe".into(),
                    args,
                    cwd: self.dir.clone(),
                }
            }
        }
    }
}

fn check_script_path(run: &str) -> Result<(), String> {
    if run.is_empty() {
        return Err("run must name the script".into());
    }
    // An option for the interpreter, not a file.
    if run.starts_with('-') {
        return Err("run cannot start with a dash".into());
    }
    let inside = Path::new(run)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if inside {
        Ok(())
    } else {
        Err("run must be a path inside the command folder".into())
    }
}

fn parse_runtime(text: &str) -> Result<Runtime, String> {
    match text {
        "windows" => Ok(Runtime::Windows),
        "wsl" => Ok(Runtime::Wsl { distro: None }),
        _ => match text.strip_prefix("wsl:") {
            // A name that starts with a dash would be read by `wsl.exe` as an option.
            Some(distro)
                if !distro.is_empty()
                    && !distro.starts_with('-')
                    && !distro.chars().any(|c| c.is_whitespace() || c.is_control()) =>
            {
                Ok(Runtime::Wsl {
                    distro: Some(distro.into()),
                })
            }
            _ => Err("runtime must be windows, wsl or wsl:<distribution>".into()),
        },
    }
}

/// The program that runs a script of this type, picked by its extension.
fn interpreter_for(runtime: &Runtime, run: &str) -> Result<Vec<String>, String> {
    let extension = Path::new(run)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let program: &[&str] = match (runtime, extension.as_deref()) {
        (Runtime::Windows, Some("py")) => &["python"],
        (Runtime::Windows, Some("ps1")) => &[
            "powershell.exe",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ],
        (Runtime::Windows, Some("vbs")) => &["cscript.exe", "//Nologo"],
        // Run on their own: Windows picks the program, `cmd` for batch files.
        (Runtime::Windows, Some("bat" | "cmd" | "exe" | "com")) => &[],
        (Runtime::Wsl { .. }, Some("py")) => &["python3"],
        (_, Some("sh" | "bash")) => &["bash"],
        (_, Some("js" | "mjs" | "cjs")) => &["node"],
        (_, Some("ts")) => &["bun"],
        (_, Some("rb")) => &["ruby"],
        (_, Some("pl")) => &["perl"],
        (_, Some("php")) => &["php"],
        // A script with a shebang line, or a program.
        (Runtime::Wsl { .. }, None) => &[],
        _ => {
            return Err(format!(
            "no known program runs {run}; list one in command, for example command = [\"python\"]"
        ))
        }
    };
    Ok(program.iter().map(|part| (*part).into()).collect())
}

/// One line of a script's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub action: Action,
}

#[derive(Deserialize)]
struct Output {
    version: u32,
    items: Vec<RawItem>,
}

#[derive(Deserialize)]
struct RawItem {
    title: String,
    subtitle: Option<String>,
    action: RawAction,
}

#[derive(Deserialize)]
struct RawAction {
    #[serde(rename = "type")]
    kind: String,
    value: String,
}

/// Reads what a script printed. Any problem is described for the script's author.
pub fn parse_output(text: &str) -> Result<Vec<ScriptItem>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let output: Output = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if output.version != PROTOCOL_VERSION {
        return Err(format!(
            "version must be {PROTOCOL_VERSION}, not {}",
            output.version
        ));
    }
    output
        .items
        .into_iter()
        .take(MAX_ITEMS)
        .enumerate()
        .map(|(index, item)| {
            read_item(item).map_err(|reason| format!("item {}: {reason}", index + 1))
        })
        .collect()
}

fn read_item(item: RawItem) -> Result<ScriptItem, String> {
    let title = item.title.trim();
    if title.is_empty() {
        return Err("title is empty".into());
    }
    let value = item.action.value;
    let action = match item.action.kind.as_str() {
        "open_url" => {
            let lower = value.to_ascii_lowercase();
            let host = lower
                .strip_prefix("https://")
                .or_else(|| lower.strip_prefix("http://"));
            // Something must follow the scheme, and nothing a person could not type.
            let valid = host.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
                && !value.chars().any(|c| c.is_whitespace() || c.is_control());
            if !valid {
                return Err("open_url takes an http or https address".into());
            }
            Action::OpenUrl { url: value }
        }
        "open_path" => {
            if value.trim().is_empty() || value.contains('\0') {
                return Err("open_path needs a path".into());
            }
            Action::OpenPath { path: value }
        }
        "copy" => Action::Copy { text: value },
        other => {
            return Err(format!(
                "action type {other:?} is not one of open_url, copy, open_path"
            ))
        }
    };
    Ok(ScriptItem {
        title: title.into(),
        subtitle: item
            .subtitle
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty()),
        action,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(manifest: &str) -> Result<ScriptCommand, String> {
        ScriptCommand::from_manifest("demo", Path::new("C:\\cmds\\demo"), manifest)
    }

    #[test]
    fn reads_a_minimal_manifest() {
        let command = command("keyword = 'Pr'\nrun = 'main.py'").unwrap();
        assert_eq!(command.id, "demo");
        assert_eq!(command.name, "demo");
        assert_eq!(command.keyword, "pr");
        assert_eq!(command.mode, Mode::Filter);
        assert!(command.show_output);
        assert_eq!(command.runtime, Runtime::Windows);
    }

    #[test]
    fn picks_the_program_from_the_extension() {
        let spec = |run: &str, runtime: &str| {
            command(&format!("keyword='x'\nrun='{run}'\nruntime='{runtime}'"))
                .map(|command| command.process("q"))
        };
        assert_eq!(spec("a.py", "windows").unwrap().program, "python");
        assert_eq!(spec("a.PY", "wsl").unwrap().args[3], "python3");
        assert_eq!(spec("a.js", "windows").unwrap().program, "node");
        assert_eq!(spec("a.sh", "windows").unwrap().program, "bash");
        assert!(spec("a.ps1", "windows")
            .unwrap()
            .program
            .starts_with("powershell"));
        assert_eq!(spec("a.vbs", "windows").unwrap().program, "cscript.exe");
        // Programs that run on their own are started by their full path.
        let full = Path::new("C:\\cmds\\demo").join("a.bat");
        assert_eq!(
            spec("a.bat", "windows").unwrap().program,
            full.to_string_lossy()
        );
        assert!(spec("a.xyz", "windows").unwrap_err().contains("command"));
        // No extension needs a shebang line, which only Linux understands.
        assert!(spec("a", "windows").is_err());
        assert!(spec("a", "wsl").is_ok());
    }

    #[test]
    fn the_query_is_one_argument_after_the_script() {
        let command = command("keyword='x'\nrun='main.py'").unwrap();
        let spec = command.process("a b; rm -rf / \"c\"");
        assert_eq!(spec.program, "python");
        assert_eq!(spec.args, ["main.py", "a b; rm -rf / \"c\""]);
        assert_eq!(spec.cwd, Path::new("C:\\cmds\\demo"));
    }

    #[test]
    fn an_empty_query_is_still_an_argument() {
        let command = command("keyword='x'\nrun='main.py'").unwrap();
        assert_eq!(command.process("").args, ["main.py", ""]);
    }

    #[test]
    fn wsl_runs_without_a_shell_in_the_command_folder() {
        let command = command("keyword='x'\nrun='go.sh'\nruntime='wsl:Ubuntu-24.04'").unwrap();
        let spec = command.process("hi");
        assert_eq!(spec.program, "wsl.exe");
        assert_eq!(
            spec.args,
            [
                "--distribution",
                "Ubuntu-24.04",
                "--cd",
                "C:\\cmds\\demo",
                "--exec",
                "bash",
                "go.sh",
                "hi"
            ]
        );
    }

    #[test]
    fn the_default_distribution_is_not_named() {
        let command = command("keyword='x'\nrun='go'\nruntime='wsl'").unwrap();
        let spec = command.process("hi");
        assert_eq!(
            spec.args,
            ["--cd", "C:\\cmds\\demo", "--exec", "./go", "hi"]
        );
    }

    #[test]
    fn a_command_list_replaces_the_guess() {
        let command = command("keyword='x'\nrun='go.xyz'\ncommand=['deno','run','-A']").unwrap();
        let spec = command.process("q");
        assert_eq!(spec.program, "deno");
        assert_eq!(spec.args, ["run", "-A", "go.xyz", "q"]);
    }

    #[test]
    fn rejects_manifests_that_could_escape_or_confuse() {
        for (manifest, reason) in [
            ("keyword='a b'\nrun='x.py'", "keyword"),
            ("keyword=''\nrun='x.py'", "keyword"),
            ("keyword='a'\nrun='../x.py'", "inside"),
            ("keyword='a'\nrun='/etc/x.py'", "inside"),
            ("keyword='a'\nrun='-m.py'", "dash"),
            ("keyword='a'\nrun='x.py'\nruntime='wsl:-d'", "runtime"),
            ("keyword='a'\nrun='x.py'\nruntime='wsl:'", "runtime"),
            ("keyword='a'\nrun='x.py'\nruntime='linux'", "runtime"),
            ("keyword='a'\nrun='x.py'\ncommand=[]", "command"),
            ("keyword='a'\nrun='x.py'\nmode='fast'", "fast"),
            ("keyword='a'\nrun='x.py'\ntypo=1", "typo"),
            ("run='x.py'", "keyword"),
        ] {
            let error = command(manifest).unwrap_err();
            assert!(error.contains(reason), "{manifest:?}: {error}");
        }
    }

    #[test]
    fn reads_the_items_of_version_one() {
        let items = parse_output(
            r#"{"version":1,"items":[
                {"title":" Open ","subtitle":"repo","action":{"type":"open_url","value":"https://example.com/x?a=1"}},
                {"title":"Copy","action":{"type":"copy","value":"hello"}},
                {"title":"Folder","action":{"type":"open_path","value":"C:\\Users"}}
            ]}"#,
        )
        .unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].title, "Open");
        assert_eq!(items[0].subtitle.as_deref(), Some("repo"));
        assert_eq!(
            items[0].action,
            Action::OpenUrl {
                url: "https://example.com/x?a=1".into()
            }
        );
        assert_eq!(items[1].subtitle, None);
        assert_eq!(
            items[1].action,
            Action::Copy {
                text: "hello".into()
            }
        );
        assert_eq!(
            items[2].action,
            Action::OpenPath {
                path: "C:\\Users".into()
            }
        );
    }

    #[test]
    fn accepts_a_byte_order_mark_and_extra_fields() {
        let text = "\u{feff}{\"version\":1,\"note\":1,\"items\":[]}";
        assert_eq!(parse_output(text), Ok(vec![]));
    }

    #[test]
    fn only_web_addresses_can_be_opened() {
        for url in [
            "file:///C:/Windows/System32/cmd.exe",
            "javascript:alert(1)",
            "ms-settings:",
            "http://",
            "https://a b",
            "ftp://example.com",
            "calc.exe",
        ] {
            let text = format!(
                r#"{{"version":1,"items":[{{"title":"t","action":{{"type":"open_url","value":{}}}}}]}}"#,
                serde_json::to_string(url).unwrap()
            );
            let error = parse_output(&text).unwrap_err();
            assert!(error.contains("open_url"), "{url}: {error}");
        }
    }

    #[test]
    fn explains_what_is_wrong_with_the_output() {
        for (text, reason) in [
            ("hello", "expected"),
            ("", "EOF"),
            (r#"{"items":[]}"#, "version"),
            (r#"{"version":2,"items":[]}"#, "version must be 1"),
            (r#"{"version":1}"#, "items"),
            (
                r#"{"version":1,"items":[{"title":"","action":{"type":"copy","value":"x"}}]}"#,
                "item 1: title is empty",
            ),
            (
                r#"{"version":1,"items":[{"title":"a","action":{"type":"copy","value":"x"}},{"title":"b","action":{"type":"run","value":"x"}}]}"#,
                "item 2",
            ),
            (
                r#"{"version":1,"items":[{"title":"a","action":{"type":"open_path","value":" "}}]}"#,
                "open_path",
            ),
        ] {
            let error = parse_output(text).unwrap_err();
            assert!(error.contains(reason), "{text}: {error}");
        }
    }

    #[test]
    fn keeps_only_as_many_items_as_can_be_shown() {
        let item = r#"{"title":"a","action":{"type":"copy","value":"x"}}"#;
        let text = format!(r#"{{"version":1,"items":[{}]}}"#, vec![item; 80].join(","));
        assert_eq!(parse_output(&text).unwrap().len(), MAX_ITEMS);
    }
}
