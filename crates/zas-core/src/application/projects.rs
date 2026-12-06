//! Git projects of the WSL distributions: found in the background, searched from
//! memory, so typing never waits for `wsl.exe`.

use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};
use std::time::Duration;

use super::{ExecError, Limits, Match, ScriptExecutor, SearchSource};
use crate::domain::{
    is_safe_distro, match_score, parse_projects, parse_windows_projects, Action, Entry, EntryKind,
    Origin, ProcessSpec, Project, ProjectTool, ResultId, Score,
};

/// A project that matches by name beats an application that matches as well.
const PROJECT_BONUS: u32 = 300;

/// Where projects are looked for when the user has not said.
pub const DEFAULT_ROOTS: [&str; 2] = ["~/proyectos", "~/projects"];

/// The same, for Windows folders. `%NAME%` is an environment variable.
pub const DEFAULT_WINDOWS_ROOTS: [&str; 3] = [
    r"%USERPROFILE%\proyectos",
    r"%USERPROFILE%\projects",
    r"%USERPROFILE%\source\repos",
];

/// Prints `path<TAB>branch<TAB>dirty` for every git repository up to two folders
/// below each root. A constant: the roots arrive as arguments, never in the text.
const SCAN_SCRIPT: &str = r#"
for r in "$@"; do
  case "$r" in "~") r="$HOME";; "~/"*) r="$HOME/${r#"~/"}";; esac
  [ -d "$r" ] || continue
  find "$r" -maxdepth 3 -name .git -prune -print 2>/dev/null
done | while IFS= read -r g; do
  d=${g%/.git}
  b=$(git -C "$d" symbolic-ref --short -q HEAD 2>/dev/null || git -C "$d" rev-parse --short HEAD 2>/dev/null)
  if [ -n "$(git -C "$d" status --porcelain --untracked-files=no 2>/dev/null | head -n 1)" ]; then c=1; else c=0; fi
  printf '%s\t%s\t%s\n' "$d" "$b" "$c"
done
"#;

const LIST_LIMITS: Limits = Limits {
    timeout: Duration::from_secs(15),
    max_output: 64 * 1024,
};
const GIT_LIMITS: Limits = Limits {
    timeout: Duration::from_secs(10),
    max_output: 64 * 1024,
};
const SCAN_LIMITS: Limits = Limits {
    timeout: Duration::from_secs(60),
    max_output: 4 * 1024 * 1024,
};

/// Finds projects through `wsl.exe`.
pub struct ProjectScanner<'a> {
    executor: &'a dyn ScriptExecutor,
}

impl<'a> ProjectScanner<'a> {
    pub fn new(executor: &'a dyn ScriptExecutor) -> Self {
        Self { executor }
    }

    /// The distributions a user works in. Docker's internal ones are left out.
    pub fn distros(&self) -> Result<Vec<String>, ExecError> {
        let spec = ProcessSpec {
            program: "wsl.exe".into(),
            args: vec!["--list".into(), "--quiet".into()],
            cwd: PathBuf::from("."),
        };
        let text = self.executor.execute(&spec, LIST_LIMITS, &|| false)?;
        Ok(parse_distros(&text))
    }

    /// Every project of one distribution. The distribution may be started by this.
    pub fn scan(&self, distro: &str, roots: &[String]) -> Result<Vec<Project>, ExecError> {
        if !is_safe_distro(distro) {
            return Ok(Vec::new());
        }
        let mut args: Vec<String> = ["-d", distro, "-e", "sh", "-c", SCAN_SCRIPT, "zas-scan"]
            .map(String::from)
            .into();
        args.extend(roots.iter().cloned());
        let spec = ProcessSpec {
            program: "wsl.exe".into(),
            args,
            cwd: PathBuf::from("."),
        };
        let text = self.executor.execute(&spec, SCAN_LIMITS, &|| false)?;
        Ok(parse_projects(distro, &text))
    }

    /// Every project of every distribution. A distribution that fails is skipped:
    /// one broken distro must not hide the projects of the others.
    pub fn scan_all(&self, roots: &[String]) -> Result<Vec<Project>, ExecError> {
        let mut found = Vec::new();
        for distro in self.distros()? {
            match self.scan(&distro, roots) {
                Ok(projects) => found.extend(projects),
                Err(error) => eprintln!("Cannot scan {distro}: {error:?}"),
            }
        }
        Ok(found)
    }
}

/// Reads the git state of repositories found in Windows folders, through `git.exe`.
/// Without Git the projects are still listed, without a branch.
pub fn windows_projects(executor: &dyn ScriptExecutor, folders: &[PathBuf]) -> Vec<Project> {
    let git = |folder: &str, args: &[&str]| -> Option<String> {
        let mut all = vec!["-C".to_owned(), folder.to_owned()];
        all.extend(args.iter().map(|a| (*a).to_owned()));
        let spec = ProcessSpec {
            program: "git.exe".into(),
            args: all,
            cwd: PathBuf::from("."),
        };
        executor.execute(&spec, GIT_LIMITS, &|| false).ok()
    };
    let lines: String = folders
        .iter()
        .filter_map(|folder| folder.to_str())
        .map(|folder| {
            let branch = git(folder, &["symbolic-ref", "--short", "-q", "HEAD"])
                .or_else(|| git(folder, &["rev-parse", "--short", "HEAD"]))
                .map(|b| b.trim().to_owned())
                .unwrap_or_default();
            let dirty = git(folder, &["status", "--porcelain", "--untracked-files=no"])
                .is_some_and(|out| !out.trim().is_empty());
            format!("{folder}\t{branch}\t{}\n", u8::from(dirty))
        })
        .collect();
    parse_windows_projects(&lines)
}

/// `wsl.exe --list` prints UTF-16, which arrives here as text with a NUL after each
/// letter. Names are ASCII in practice, so dropping the NULs and the byte order
/// mark recovers them; one that is not is left out by the safety check.
fn parse_distros(text: &str) -> Vec<String> {
    text.replace(['\0', '\u{feff}'], "")
        .lines()
        .map(|line| line.trim().trim_end_matches("(Default)").trim())
        .filter(|name| is_safe_distro(name) && !name.starts_with("docker-desktop"))
        .map(String::from)
        .collect()
}

/// The projects found, as a source of results.
#[derive(Default)]
pub struct ProjectCatalog {
    projects: RwLock<Vec<Project>>,
}

impl ProjectCatalog {
    pub fn replace(&self, projects: Vec<Project>) {
        *self
            .projects
            .write()
            .unwrap_or_else(PoisonError::into_inner) = projects;
    }

    pub fn len(&self) -> usize {
        self.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn read(&self) -> RwLockReadGuard<'_, Vec<Project>> {
        self.projects.read().unwrap_or_else(PoisonError::into_inner)
    }
}

fn place_of(origin: &Origin) -> &str {
    match origin {
        Origin::Windows => "Windows",
        Origin::Wsl(distro) => distro,
    }
}

fn entry_of(project: &Project) -> Entry {
    let open = |tool| Action::OpenProject {
        origin: project.origin.clone(),
        path: project.path.clone(),
        tool,
    };
    let branch = match (&project.branch, project.dirty) {
        (Some(branch), true) => format!("{branch} ●"),
        (Some(branch), false) => branch.clone(),
        (None, _) => "–".into(),
    };
    let mut entry = Entry::new(
        ResultId(format!(
            "project:{}:{}",
            place_of(&project.origin),
            project.path
        )),
        project.name().to_owned(),
        EntryKind::Project,
        open(ProjectTool::Code),
    );
    entry.subtitle = Some(format!(
        "{branch} · {} · {}",
        place_of(&project.origin),
        project.path
    ));
    entry.badge = Some("⎇".into());
    entry.alternatives = vec![
        open(ProjectTool::Terminal),
        open(ProjectTool::Claude),
        open(ProjectTool::CodeWindows),
    ];
    entry
}

/// The words that ask for a project in VS Code, with the choice of WSL or Windows.
const CODE_WORDS: [&str; 2] = ["code", "vscode"];

/// The text after the keyword, when the query starts with one and something follows.
fn code_query(query: &str) -> Option<&str> {
    let (word, rest) = query.trim_start().split_once(char::is_whitespace)?;
    let rest = rest.trim();
    (!rest.is_empty() && CODE_WORDS.iter().any(|w| w.eq_ignore_ascii_case(word))).then_some(rest)
}

/// One way to open `project` in VS Code, as a result of its own.
fn code_entry(project: &Project, tool: ProjectTool, place: &str) -> Entry {
    let mut entry = entry_of(project);
    entry.id = ResultId(format!("{}:{place}", entry.id.0));
    entry.title = format!("{} ({place})", project.name());
    entry.action = Action::OpenProject {
        origin: project.origin.clone(),
        path: project.path.clone(),
        tool,
    };
    entry.alternatives.clear();
    entry
}

impl SearchSource for ProjectCatalog {
    fn claims(&self, query: &str) -> bool {
        code_query(query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        if let Some(name) = code_query(query) {
            return self
                .read()
                .iter()
                .filter_map(|project| {
                    let score = match_score(name, project.name())?;
                    let ways: &[(ProjectTool, &str, u32)] = match project.origin {
                        Origin::Windows => &[(ProjectTool::Code, "Windows", 0)],
                        Origin::Wsl(_) => &[
                            (ProjectTool::Code, "WSL", 1),
                            (ProjectTool::CodeWindows, "Windows", 0),
                        ],
                    };
                    Some(ways.iter().map(move |&(tool, place, bonus)| Match {
                        entry: code_entry(project, tool, place),
                        score: Score(score.0 + PROJECT_BONUS + bonus),
                    }))
                })
                .flatten()
                .collect();
        }
        self.read()
            .iter()
            .filter_map(|project| {
                let score = match_score(query, project.name())?;
                Some(Match {
                    entry: entry_of(project),
                    score: Score(score.0 + PROJECT_BONUS),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::application::{RunEnd, StreamKind};

    struct Wsl {
        calls: Mutex<Vec<Vec<String>>>,
    }

    impl ScriptExecutor for Wsl {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _: Limits,
            _: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            self.calls.lock().unwrap().push(spec.args.clone());
            if spec.args[0] == "--list" {
                // What wsl.exe prints once decoded as if it were UTF-8.
                let utf16: String = "Ubuntu (Default)\r\ndocker-desktop\r\nDebian\r\n"
                    .chars()
                    .flat_map(|c| [c, '\0'])
                    .collect();
                return Ok(format!("\u{feff}{utf16}"));
            }
            if spec.args[1] == "Debian" {
                return Err(ExecError::TimedOut);
            }
            Ok("/home/a/zas\tmain\t1\n/home/a/api\tdev\t0\n".into())
        }

        fn start(&self, _: &ProcessSpec) -> Result<(), String> {
            unreachable!()
        }

        fn stream(
            &self,
            _: &ProcessSpec,
            _: usize,
            _: &mut (dyn FnMut(StreamKind, &str) + Send),
            _: &(dyn Fn() -> bool + Sync),
        ) -> RunEnd {
            unreachable!()
        }
    }

    fn wsl() -> Wsl {
        Wsl {
            calls: Mutex::new(Vec::new()),
        }
    }

    #[test]
    fn lists_distros_without_the_docker_ones() {
        let executor = wsl();
        let names = ProjectScanner::new(&executor).distros().unwrap();
        assert_eq!(names, ["Ubuntu", "Debian"]);
    }

    #[test]
    fn a_broken_distro_does_not_hide_the_others() {
        let executor = wsl();
        let found = ProjectScanner::new(&executor)
            .scan_all(&["~/work".to_owned()])
            .unwrap();
        assert_eq!(found.len(), 2);
        assert!(found
            .iter()
            .all(|p| p.origin == Origin::Wsl("Ubuntu".into())));
    }

    #[test]
    fn roots_travel_as_arguments_after_the_constant_script() {
        let executor = wsl();
        ProjectScanner::new(&executor)
            .scan("Ubuntu", &["~/a b".to_owned(), "/srv".to_owned()])
            .unwrap();
        let calls = executor.calls.lock().unwrap();
        let args = &calls[0];
        assert_eq!(&args[..4], ["-d", "Ubuntu", "-e", "sh"]);
        assert_eq!(&args[args.len() - 3..], ["zas-scan", "~/a b", "/srv"]);
    }

    #[test]
    fn finds_a_project_by_name_and_offers_three_tools() {
        let catalog = ProjectCatalog::default();
        catalog.replace(parse_projects(
            "Ubuntu",
            "/home/a/zas\tmain\t1\n/home/a/api\tdev\t0\n",
        ));
        let found = catalog.search("za");
        assert_eq!(found.len(), 1);
        let entry = &found[0].entry;
        assert_eq!(entry.title, "zas");
        assert_eq!(entry.kind, EntryKind::Project);
        assert!(entry
            .subtitle
            .as_deref()
            .unwrap()
            .starts_with("main ● · Ubuntu"));
        assert!(matches!(
            entry.action,
            Action::OpenProject {
                tool: ProjectTool::Code,
                ..
            }
        ));
        assert_eq!(entry.alternatives.len(), 3);
    }

    #[test]
    fn the_code_keyword_offers_wsl_and_windows_for_each_match() {
        let catalog = ProjectCatalog::default();
        catalog.replace(parse_projects(
            "Ubuntu",
            "/home/a/zas\tmain\t0\n/home/a/api\tdev\t0\n",
        ));
        assert!(catalog.claims("code zas"));
        assert!(!catalog.claims("code"));
        assert!(!catalog.claims("codex zas"));
        let found = catalog.search("code zas");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].entry.title, "zas (WSL)");
        assert_eq!(found[1].entry.title, "zas (Windows)");
        assert_ne!(found[0].entry.id, found[1].entry.id);
        assert!(found[0].score > found[1].score);
        assert!(matches!(
            found[1].entry.action,
            Action::OpenProject {
                tool: ProjectTool::CodeWindows,
                ..
            }
        ));
    }

    #[test]
    fn windows_projects_get_their_git_state_from_git() {
        struct Git;
        impl ScriptExecutor for Git {
            fn execute(
                &self,
                spec: &ProcessSpec,
                _: Limits,
                _: &(dyn Fn() -> bool + Sync),
            ) -> Result<String, ExecError> {
                assert_eq!(spec.program, "git.exe");
                match spec.args[2].as_str() {
                    "symbolic-ref" => Ok("main\n".into()),
                    _ => Ok(" M file\n".into()),
                }
            }
            fn start(&self, _: &ProcessSpec) -> Result<(), String> {
                unreachable!()
            }
            fn stream(
                &self,
                _: &ProcessSpec,
                _: usize,
                _: &mut (dyn FnMut(StreamKind, &str) + Send),
                _: &(dyn Fn() -> bool + Sync),
            ) -> RunEnd {
                unreachable!()
            }
        }
        let found = windows_projects(&Git, &[PathBuf::from(r"C:\Users\a\proyectos\zas")]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].origin, Origin::Windows);
        assert_eq!(found[0].name(), "zas");
        assert_eq!(found[0].branch.as_deref(), Some("main"));
        assert!(found[0].dirty);
    }

    #[test]
    fn code_keyword_offers_a_single_windows_result_for_windows_projects() {
        let catalog = ProjectCatalog::default();
        catalog.replace(parse_windows_projects("C:\\p\\zas\tmain\t0\n"));
        let found = catalog.search("code zas");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].entry.title, "zas (Windows)");
    }

    #[test]
    fn an_empty_query_lists_no_projects() {
        let catalog = ProjectCatalog::default();
        catalog.replace(parse_projects("Ubuntu", "/home/a/zas\tmain\t0\n"));
        assert!(catalog.search("").is_empty());
    }
}
