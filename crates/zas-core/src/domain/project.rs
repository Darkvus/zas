//! Git projects that live inside a WSL distribution.

use super::{Origin, ProcessSpec};
use std::path::PathBuf;

/// What a project is opened with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTool {
    /// Visual Studio Code, attached to the distribution (Remote WSL).
    Code,
    /// Visual Studio Code for Windows, on the folder through `\\wsl.localhost`, in a new window.
    CodeWindows,
    /// A Windows Terminal tab in the project folder.
    Terminal,
    /// Claude Code, in a Windows Terminal tab in the project folder.
    Claude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub origin: Origin,
    /// Absolute path: a Linux path inside the distribution, or a Windows path.
    pub path: String,
    pub branch: Option<String>,
    /// There are changes to tracked files that are not committed.
    pub dirty: bool,
}

impl Project {
    /// The folder's own name.
    pub fn name(&self) -> &str {
        self.path
            .rsplit(['/', '\\'])
            .find(|p| !p.is_empty())
            .unwrap_or(&self.path)
    }
}

/// Whether `distro` can be passed to `wsl.exe` and shown as it is.
pub fn is_safe_distro(distro: &str) -> bool {
    !distro.is_empty()
        && !distro.starts_with('-')
        && distro
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Whether `path` can be handed to Windows Terminal, which reads `;` as the end of
/// a command, and to `wsl.exe` without being taken for an option.
pub fn is_safe_path(path: &str) -> bool {
    path.starts_with('/') && !path.chars().any(|c| c.is_control() || c == ';')
}

/// Whether `path` can be passed to a `.cmd` launcher, which reads these as shell syntax.
pub fn is_safe_for_cmd(path: &str) -> bool {
    !path
        .chars()
        .any(|c| matches!(c, '&' | '|' | '^' | '%' | '"' | '<' | '>' | '!' | '(' | ')'))
}

/// Whether `path` is a Windows folder that can be handed to `code.cmd` and Windows
/// Terminal: a drive letter, no control characters, no `;`, nothing `cmd` reads.
pub fn is_safe_windows_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && b[2] == b'\\'
        && !path.chars().any(|c| c.is_control() || c == ';')
        && is_safe_for_cmd(path)
}

/// Reads what a Windows scan finds: `path<TAB>branch<TAB>0 or 1` per line.
pub fn parse_windows_projects(text: &str) -> Vec<Project> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.trim_end_matches('\r').split('\t');
            let path = fields.next()?;
            let branch = fields.next()?;
            let dirty = fields.next()?;
            if fields.next().is_some() || !is_safe_windows_path(path) {
                return None;
            }
            Some(Project {
                origin: Origin::Windows,
                path: path.to_owned(),
                branch: (!branch.is_empty()).then(|| branch.to_owned()),
                dirty: dirty == "1",
            })
        })
        .collect()
}

/// Reads what the scan script prints: `path<TAB>branch<TAB>0 or 1` per line.
/// Lines that cannot be used are left out instead of failing the whole scan.
pub fn parse_projects(distro: &str, text: &str) -> Vec<Project> {
    if !is_safe_distro(distro) {
        return Vec::new();
    }
    text.lines()
        .filter_map(|line| {
            let mut fields = line.trim_end_matches('\r').split('\t');
            let path = fields.next()?;
            let branch = fields.next()?;
            let dirty = fields.next()?;
            if fields.next().is_some() || !is_safe_path(path) || path == "/" {
                return None;
            }
            Some(Project {
                origin: Origin::Wsl(distro.to_owned()),
                path: path.to_owned(),
                branch: (!branch.is_empty()).then(|| branch.to_owned()),
                dirty: dirty == "1",
            })
        })
        .collect()
}

/// The process that opens a project. Nothing here goes through a shell: the pieces
/// are separate arguments, and the only command line is a constant.
pub fn launch_spec(origin: &Origin, path: &str, tool: ProjectTool) -> Result<ProcessSpec, String> {
    let strings = |parts: &[&str]| parts.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>();
    let (program, args) = match origin {
        Origin::Windows => {
            if !is_safe_windows_path(path) {
                return Err("that project cannot be opened".into());
            }
            match tool {
                ProjectTool::Code | ProjectTool::CodeWindows => {
                    ("code.cmd", vec!["-n".to_owned(), path.to_owned()])
                }
                ProjectTool::Terminal => ("wt.exe", strings(&["new-tab", "-d", path])),
                ProjectTool::Claude => (
                    "wt.exe",
                    strings(&["new-tab", "-d", path, "cmd.exe", "/c", "claude"]),
                ),
            }
        }
        Origin::Wsl(distro) => {
            if !is_safe_distro(distro) || !is_safe_path(path) {
                return Err("that project cannot be opened".into());
            }
            match tool {
                ProjectTool::Code => (
                    "wsl.exe",
                    strings(&["-d", distro, "--cd", path, "-e", "code", "."]),
                ),
                ProjectTool::CodeWindows => {
                    if !is_safe_for_cmd(path) || path.contains('\\') {
                        return Err("that project cannot be opened in Windows".into());
                    }
                    let unc = format!("\\\\wsl.localhost\\{distro}{}", path.replace('/', "\\"));
                    ("code.cmd", vec!["-n".to_owned(), unc])
                }
                ProjectTool::Terminal => (
                    "wt.exe",
                    strings(&["new-tab", "wsl.exe", "-d", distro, "--cd", path]),
                ),
                ProjectTool::Claude => (
                    "wt.exe",
                    strings(&[
                        "new-tab", "wsl.exe", "-d", distro, "--cd", path, "-e", "bash", "-lc",
                        "claude",
                    ]),
                ),
            }
        }
    };
    Ok(ProcessSpec {
        program: program.into(),
        args,
        cwd: PathBuf::from("."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_one_project_per_line() {
        let text = "/home/a/zas\tmain\t1\n/home/a/old\t\t0\n";
        let found = parse_projects("Ubuntu", text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name(), "zas");
        assert_eq!(found[0].branch.as_deref(), Some("main"));
        assert!(found[0].dirty);
        assert_eq!(found[1].branch, None);
        assert!(!found[1].dirty);
    }

    #[test]
    fn skips_lines_that_are_not_projects() {
        let text = "garbage\n/ok/x\tmain\t0\n/semi;colon\tmain\t0\nrelative/p\tm\t0\n/a\tb\t0\textra\n/\tm\t0\n";
        let found = parse_projects("Ubuntu", text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "/ok/x");
    }

    #[test]
    fn windows_code_opens_the_unc_path_in_a_new_window() {
        let spec = launch_spec(
            &Origin::Wsl("Ubuntu".into()),
            "/home/a/my app",
            ProjectTool::CodeWindows,
        )
        .unwrap();
        assert_eq!(spec.program, "code.cmd");
        assert_eq!(spec.args, ["-n", r"\\wsl.localhost\Ubuntu\home\a\my app"]);
    }

    #[test]
    fn windows_code_refuses_shell_syntax_in_the_path() {
        for path in [
            "/p/a&calc",
            "/p/%PATH%",
            "/p/a|b",
            "/p/\"x",
            "/p/a^b",
            "/p/a\\b",
        ] {
            assert!(
                launch_spec(
                    &Origin::Wsl("Ubuntu".into()),
                    path,
                    ProjectTool::CodeWindows
                )
                .is_err(),
                "{path}"
            );
        }
    }

    #[test]
    fn windows_projects_open_with_windows_tools() {
        let w = Origin::Windows;
        let code = launch_spec(&w, r"C:\Users\a\my app", ProjectTool::Code).unwrap();
        assert_eq!(
            (code.program.as_str(), code.args[1].as_str()),
            ("code.cmd", r"C:\Users\a\my app")
        );
        let term = launch_spec(&w, r"C:\p\x", ProjectTool::Terminal).unwrap();
        assert_eq!(term.args, ["new-tab", "-d", r"C:\p\x"]);
    }

    #[test]
    fn windows_paths_must_be_absolute_and_free_of_shell_syntax() {
        for path in [
            r"C:\p;calc",
            r"C:\p&x",
            "relative\\x",
            r"\\\\server\share",
            "C:",
            r"C:\%X%",
        ] {
            assert!(!is_safe_windows_path(path), "{path}");
            assert!(launch_spec(&Origin::Windows, path, ProjectTool::Code).is_err());
        }
        assert!(parse_windows_projects("C:\\p&x\tmain\t0\n").is_empty());
    }

    #[test]
    fn windows_line_endings_are_tolerated() {
        assert_eq!(parse_projects("Ubuntu", "/p/x\tmain\t0\r\n").len(), 1);
    }

    #[test]
    fn a_distro_name_that_looks_like_an_option_is_refused() {
        assert!(parse_projects("--exec", "/p/x\tmain\t0").is_empty());
        assert!(launch_spec(&Origin::Wsl("-d".into()), "/p", ProjectTool::Code).is_err());
        assert!(launch_spec(
            &Origin::Wsl("Ubuntu".into()),
            "/p;calc",
            ProjectTool::Terminal
        )
        .is_err());
    }

    #[test]
    fn code_attaches_vs_code_through_the_distro() {
        let spec = launch_spec(
            &Origin::Wsl("Ubuntu".into()),
            "/home/a/my proj",
            ProjectTool::Code,
        )
        .unwrap();
        assert_eq!(spec.program, "wsl.exe");
        assert_eq!(
            spec.args,
            ["-d", "Ubuntu", "--cd", "/home/a/my proj", "-e", "code", "."]
        );
    }

    #[test]
    fn the_path_stays_one_argument() {
        let spec = launch_spec(
            &Origin::Wsl("Ubuntu".into()),
            "/a/b & c",
            ProjectTool::Claude,
        )
        .unwrap();
        assert_eq!(spec.program, "wt.exe");
        assert!(spec.args.contains(&"/a/b & c".to_owned()));
        assert_eq!(spec.args.last().map(String::as_str), Some("claude"));
    }
}
