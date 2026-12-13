use super::{Message, Origin, ProjectTool, SystemCommand};

/// Identifies a result. The UI only ever sends this back, never a command or a path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResultId(pub String);

/// What running a result does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    LaunchApp {
        app_id: String,
    },
    /// Always `http` or `https`; see `script::parse_output`.
    OpenUrl {
        url: String,
    },
    OpenPath {
        path: String,
    },
    Copy {
        text: String,
    },
    /// Copies `text`, then types it into the window that had the focus before the
    /// launcher, as if the user pressed `Ctrl+V` there.
    PasteText {
        text: String,
    },
    /// Types `text` into the search box, as when picking a command from the list.
    Complete {
        text: String,
    },
    /// Forgets what the clipboard history holds.
    ClearClipboardHistory,
    /// Takes a screenshot.
    Capture,
    /// Brings an open window to the front. The handle is checked against the
    /// windows that exist when it runs.
    FocusWindow {
        handle: i64,
    },
    /// Locks, sleeps, restarts… the machine. Asking first is the search's job.
    System(SystemCommand),
    /// Takes a screenshot after a pause, to catch menus and tooltips.
    CaptureAfter {
        seconds: u32,
    },
    /// Copies a picture of every screen to the clipboard.
    CaptureAll,
    /// Opens the settings window.
    Settings,
    /// Opens a page of the wiki, named by its id in `HELP_TOPICS`, in the browser.
    OpenHelp {
        topic: String,
    },
    /// Opens a project of a WSL distribution with a tool.
    OpenProject {
        origin: Origin,
        path: String,
        tool: ProjectTool,
    },
    /// Ends the process that owns a port.
    StopProcess {
        origin: Origin,
        pid: u32,
    },
    /// Starts a script command. With `show_output` the launcher stays open and
    /// shows what it prints; without, the command runs on its own.
    RunScript {
        command: String,
        argument: String,
        show_output: bool,
    },
}

impl Action {
    /// Whether the launcher has more to show after this action, instead of
    /// getting out of the way.
    pub fn keeps_window_open(&self) -> bool {
        matches!(
            self,
            Action::RunScript {
                show_output: true,
                ..
            }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Application,
    /// A command that is not a program: a keyword to type, or something Zas does.
    Keyword,
    /// A result printed by a script command.
    Script,
    /// A script command that failed. Running it copies the technical detail.
    ScriptError,
    /// A git repository inside a WSL distribution.
    Project,
    /// A port something listens on.
    Port,
    /// A window that is open on the desktop.
    Window,
    /// A file found by Everything.
    File,
    /// Something copied lately.
    Clip,
    /// A text kept under a keyword, from `snippets.toml`.
    Snippet,
    /// A page of the help.
    Help,
    /// An emoji or a symbol, found by name.
    Emoji,
    /// The answer to a sum typed in the search box.
    Calculation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: ResultId,
    pub title: String,
    /// A second line that replaces the name of the kind.
    pub subtitle: Option<String>,
    /// Replaces the title with a translated message.
    pub reason: Option<Message>,
    /// Replaces the subtitle with a translated message.
    pub hint: Option<Message>,
    /// What the tile beside the title shows, such as a keyword. Without it the UI
    /// uses the first letter of the title.
    pub badge: Option<String>,
    pub kind: EntryKind,
    pub action: Action,
    /// Other things to do with the result, chosen with a modifier key.
    pub alternatives: Vec<Action>,
}

impl Entry {
    pub fn new(id: ResultId, title: String, kind: EntryKind, action: Action) -> Self {
        Self {
            id,
            title,
            subtitle: None,
            reason: None,
            hint: None,
            badge: None,
            kind,
            action,
            alternatives: Vec::new(),
        }
    }
}
