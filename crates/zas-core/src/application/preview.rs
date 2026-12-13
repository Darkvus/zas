//! The preview pane: a look at the selected project, file or clipboard entry,
//! without running it.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use super::{Limits, ScriptExecutor};
use crate::domain::{
    file_content, parse_commits, parse_status, readme_head, Action, EntryKind, FileContent, Origin,
    Preview, ProcessSpec, FILE_HEAD_BYTES, README_HEAD_BYTES,
};

/// The preview is only worth having if it is quick.
const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(4),
    max_output: 64 * 1024,
};

/// Printed by `sh -c`, with the project folder as its first argument: the top of
/// the first README that exists. A constant, so nothing typed is ever in it.
const README_SCRIPT: &str = r#"
for f in README.md README.markdown README.txt README readme.md; do
  if [ -f "$1/$f" ]; then head -c 4096 -- "$1/$f"; exit 0; fi
done
exit 0
"#;
/// The names of a README in a Windows folder, in the order they are tried.
const README_NAMES: [&str; 5] = [
    "README.md",
    "README.markdown",
    "README.txt",
    "README",
    "readme.md",
];

/// What the file system says about a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileInfo {
    pub size: u64,
    /// Seconds since 1970.
    pub modified: Option<u64>,
    pub is_dir: bool,
}

/// Reads files for the preview.
pub trait FileReader: Send + Sync {
    fn info(&self, path: &str) -> Option<FileInfo>;
    /// At most `max` bytes from the start.
    fn read_head(&self, path: &str, max: usize) -> Option<Vec<u8>>;
}

pub struct Previewer {
    executor: Arc<dyn ScriptExecutor>,
    files: Arc<dyn FileReader>,
}

impl Previewer {
    pub fn new(executor: Arc<dyn ScriptExecutor>, files: Arc<dyn FileReader>) -> Self {
        Self { executor, files }
    }

    /// None for a result that has nothing to preview.
    pub fn preview(&self, kind: EntryKind, action: &Action) -> Option<Preview> {
        match (kind, action) {
            (EntryKind::Project, Action::OpenProject { origin, path, .. }) => {
                Some(self.project(origin, path))
            }
            (EntryKind::File, Action::OpenPath { path }) => Some(self.file(path)),
            (EntryKind::Clip | EntryKind::Snippet, Action::Copy { text }) => Some(Preview::Clip {
                text: text.clone(),
                chars: text.chars().count(),
            }),
            _ => None,
        }
    }

    fn run(&self, program: &str, args: Vec<String>) -> Option<String> {
        let spec = ProcessSpec {
            program: program.into(),
            args,
            cwd: PathBuf::from("."),
        };
        self.executor.execute(&spec, LIMITS, &|| false).ok()
    }

    /// `git -C path <args>`, in Windows or through the distribution.
    fn git(&self, origin: &Origin, path: &str, args: &[&str]) -> Option<String> {
        let mut all: Vec<String> = Vec::new();
        let program = match origin {
            Origin::Windows => "git.exe",
            Origin::Wsl(distro) => {
                all.extend(["-d", distro, "-e", "git"].map(String::from));
                "wsl.exe"
            }
        };
        all.extend(["-C", path].map(String::from));
        all.extend(args.iter().map(|a| (*a).to_owned()));
        self.run(program, all)
    }

    fn readme(&self, origin: &Origin, path: &str) -> Option<String> {
        let text = match origin {
            Origin::Windows => README_NAMES.iter().find_map(|name| {
                let bytes = self
                    .files
                    .read_head(&format!("{path}\\{name}"), README_HEAD_BYTES)?;
                Some(String::from_utf8_lossy(&bytes).into_owned())
            })?,
            Origin::Wsl(distro) => self.run(
                "wsl.exe",
                [
                    "-d",
                    distro,
                    "-e",
                    "sh",
                    "-c",
                    README_SCRIPT,
                    "zas-readme",
                    path,
                ]
                .map(String::from)
                .into(),
            )?,
        };
        readme_head(&text)
    }

    fn project(&self, origin: &Origin, path: &str) -> Preview {
        // Three processes, none of which waits for the others.
        let (status, log, readme) = thread::scope(|scope| {
            let status = scope.spawn(|| {
                self.git(
                    origin,
                    path,
                    &["status", "--porcelain=v1", "-b", "--untracked-files=no"],
                )
            });
            let log = scope.spawn(|| self.git(origin, path, &["log", "--oneline", "-5"]));
            let readme = self.readme(origin, path);
            (
                status.join().ok().flatten(),
                log.join().ok().flatten(),
                readme,
            )
        });
        let (branch, dirty) = status.as_deref().map_or((None, false), parse_status);
        Preview::Project {
            place: match origin {
                Origin::Windows => "Windows".into(),
                Origin::Wsl(distro) => distro.clone(),
            },
            path: path.to_owned(),
            branch,
            dirty,
            commits: log.as_deref().map(parse_commits).unwrap_or_default(),
            readme,
        }
    }

    fn file(&self, path: &str) -> Preview {
        let Some(info) = self.files.info(path) else {
            return Preview::File {
                path: path.to_owned(),
                size: None,
                modified: None,
                content: FileContent::Unreadable,
            };
        };
        let content = if info.is_dir {
            FileContent::Folder
        } else {
            self.files
                .read_head(path, FILE_HEAD_BYTES)
                .map_or(FileContent::Unreadable, |head| {
                    file_content(&head, info.size)
                })
        };
        Preview::File {
            path: path.to_owned(),
            size: (!info.is_dir).then_some(info.size),
            modified: info.modified,
            content,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{ExecError, RunEnd, StreamKind};
    use crate::domain::ProjectTool;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        calls: Mutex<Vec<(String, Vec<String>)>>,
    }

    impl ScriptExecutor for Fake {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _: Limits,
            _: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            self.calls
                .lock()
                .unwrap()
                .push((spec.program.clone(), spec.args.clone()));
            let has = |word: &str| spec.args.iter().any(|a| a == word);
            if has("status") {
                Ok("## main...origin/main\n M a.rs\n".into())
            } else if has("log") {
                Ok("a1 one\nb2 two\n".into())
            } else if has("zas-readme") {
                Ok("\n# Title\nbody\n".into())
            } else {
                Err(ExecError::TimedOut)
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

    struct Files(Option<(FileInfo, Vec<u8>)>);

    impl FileReader for Files {
        fn info(&self, _: &str) -> Option<FileInfo> {
            self.0.as_ref().map(|(info, _)| *info)
        }
        fn read_head(&self, path: &str, max: usize) -> Option<Vec<u8>> {
            if path.ends_with("README.md") {
                return Some(b"# Win readme\n".to_vec());
            }
            self.0.as_ref().map(|(_, bytes)| {
                let n = bytes.len().min(max);
                bytes[..n].to_vec()
            })
        }
    }

    fn previewer(fake: &Arc<Fake>, files: Files) -> Previewer {
        Previewer::new(Arc::clone(fake) as _, Arc::new(files))
    }

    fn open(origin: Origin, path: &str) -> Action {
        Action::OpenProject {
            origin,
            path: path.into(),
            tool: ProjectTool::Code,
        }
    }

    #[test]
    fn a_wsl_project_asks_git_through_the_distribution_with_fixed_arguments() {
        let fake = Arc::new(Fake::default());
        let preview = previewer(&fake, Files(None)).preview(
            EntryKind::Project,
            &open(Origin::Wsl("Ubuntu".into()), "/home/me/zas"),
        );
        assert_eq!(
            preview,
            Some(Preview::Project {
                place: "Ubuntu".into(),
                path: "/home/me/zas".into(),
                branch: Some("main".into()),
                dirty: true,
                commits: vec!["a1 one".into(), "b2 two".into()],
                readme: Some("# Title\nbody".into()),
            })
        );
        let calls = fake.calls.lock().unwrap();
        let log = calls
            .iter()
            .find(|(_, args)| args.contains(&"log".to_owned()))
            .unwrap();
        assert_eq!(log.0, "wsl.exe");
        assert_eq!(
            log.1,
            [
                "-d",
                "Ubuntu",
                "-e",
                "git",
                "-C",
                "/home/me/zas",
                "log",
                "--oneline",
                "-5"
            ]
        );
        let readme = calls
            .iter()
            .find(|(_, args)| args.contains(&"zas-readme".to_owned()))
            .unwrap();
        assert_eq!(readme.1.last().unwrap(), "/home/me/zas");
    }

    #[test]
    fn a_windows_project_uses_git_exe_and_reads_its_readme_directly() {
        let fake = Arc::new(Fake::default());
        let preview = previewer(&fake, Files(None))
            .preview(EntryKind::Project, &open(Origin::Windows, r"C:\dev\zas"));
        let Some(Preview::Project { place, readme, .. }) = preview else {
            panic!("project expected");
        };
        assert_eq!(place, "Windows");
        assert_eq!(readme.as_deref(), Some("# Win readme"));
        let calls = fake.calls.lock().unwrap();
        assert!(calls
            .iter()
            .all(|(program, args)| program == "git.exe" && args[..2] == ["-C", r"C:\dev\zas"]));
    }

    #[test]
    fn a_project_without_git_output_still_shows_its_path() {
        struct Failing;
        impl ScriptExecutor for Failing {
            fn execute(
                &self,
                _: &ProcessSpec,
                _: Limits,
                _: &(dyn Fn() -> bool + Sync),
            ) -> Result<String, ExecError> {
                Err(ExecError::TimedOut)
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
        let previewer = Previewer::new(Arc::new(Failing), Arc::new(Files(None)));
        let preview = previewer.preview(
            EntryKind::Project,
            &open(Origin::Wsl("Ubuntu".into()), "/home/me/zas"),
        );
        assert_eq!(
            preview,
            Some(Preview::Project {
                place: "Ubuntu".into(),
                path: "/home/me/zas".into(),
                branch: None,
                dirty: false,
                commits: vec![],
                readme: None,
            })
        );
    }

    fn file_preview(files: Files) -> Preview {
        previewer(&Arc::new(Fake::default()), files)
            .preview(
                EntryKind::File,
                &Action::OpenPath {
                    path: r"C:\a\b.txt".into(),
                },
            )
            .unwrap()
    }

    #[test]
    fn a_text_file_shows_size_date_and_lines() {
        let info = FileInfo {
            size: 6,
            modified: Some(1_700_000_000),
            is_dir: false,
        };
        assert_eq!(
            file_preview(Files(Some((info, b"a\nb\nc\n".to_vec())))),
            Preview::File {
                path: r"C:\a\b.txt".into(),
                size: Some(6),
                modified: Some(1_700_000_000),
                content: FileContent::Text {
                    text: "a\nb\nc".into(),
                    truncated: false
                },
            }
        );
    }

    #[test]
    fn a_binary_file_shows_no_content_and_a_missing_one_says_so() {
        let info = FileInfo {
            size: 4,
            modified: None,
            is_dir: false,
        };
        let Preview::File { content, .. } = file_preview(Files(Some((info, vec![1, 0, 2, 3]))))
        else {
            panic!("file expected");
        };
        assert_eq!(content, FileContent::Binary);
        let Preview::File { content, size, .. } = file_preview(Files(None)) else {
            panic!("file expected");
        };
        assert_eq!((content, size), (FileContent::Unreadable, None));
    }

    #[test]
    fn a_folder_has_no_size_and_no_content() {
        let info = FileInfo {
            size: 4096,
            modified: None,
            is_dir: true,
        };
        let Preview::File { content, size, .. } = file_preview(Files(Some((info, vec![])))) else {
            panic!("file expected");
        };
        assert_eq!((content, size), (FileContent::Folder, None));
    }

    #[test]
    fn a_snippet_shows_the_text_it_would_copy() {
        let preview = previewer(&Arc::new(Fake::default()), Files(None))
            .preview(EntryKind::Snippet, &Action::Copy { text: "Hi".into() });
        assert_eq!(
            preview,
            Some(Preview::Clip {
                text: "Hi".into(),
                chars: 2
            })
        );
    }

    #[test]
    fn a_clip_shows_its_whole_text() {
        let preview = previewer(&Arc::new(Fake::default()), Files(None)).preview(
            EntryKind::Clip,
            &Action::Copy {
                text: "héllo\nworld".into(),
            },
        );
        assert_eq!(
            preview,
            Some(Preview::Clip {
                text: "héllo\nworld".into(),
                chars: 11
            })
        );
    }

    #[test]
    fn other_results_have_no_preview() {
        let previewer = previewer(&Arc::new(Fake::default()), Files(None));
        assert_eq!(
            previewer.preview(
                EntryKind::Application,
                &Action::LaunchApp { app_id: "x".into() }
            ),
            None
        );
        // A copy that is not a clipboard entry, such as a calculation.
        assert_eq!(
            previewer.preview(EntryKind::Calculation, &Action::Copy { text: "4".into() }),
            None
        );
    }
}
