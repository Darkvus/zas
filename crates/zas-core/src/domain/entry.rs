/// Identifies a result. The UI only ever sends this back, never a command or a path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResultId(pub String);

/// What running a result does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    LaunchApp { app_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Application,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: ResultId,
    pub title: String,
    pub kind: EntryKind,
    pub action: Action,
}
