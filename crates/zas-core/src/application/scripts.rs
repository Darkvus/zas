//! Script commands as a source of results. `keyword query` runs the command of that
//! keyword with the query as its argument and lists what it prints.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use super::{ActionRunner, Match, SearchSource};
use crate::domain::{
    match_score, normalize, parse_output, Action, Entry, EntryKind, Message, Mode, ProcessSpec,
    ResultId, Score, ScriptCommand,
};

/// How long a script may run, and how much it may print.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub timeout: Duration,
    pub max_output: usize,
}

impl Limits {
    pub const DEFAULT: Limits = Limits {
        timeout: Duration::from_secs(2),
        max_output: 1024 * 1024,
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecError {
    /// A newer search made the answer useless.
    Cancelled,
    TimedOut,
    TooLarge,
    Failed {
        code: Option<i32>,
        detail: String,
    },
    CannotStart(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Out,
    Err,
}

/// How a command that shows its output ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEnd {
    Exited(Option<i32>),
    Cancelled,
    /// It printed more than the limit and was stopped.
    TooLarge,
    CannotStart(String),
}

/// Where the output of a command goes while it runs. `run` tells one command from
/// the next, so a late word from an old one is never taken for the new one.
pub trait RunSink: Send + Sync {
    fn started(&self, run: u64, name: &str);
    fn output(&self, run: u64, stream: StreamKind, text: &str);
    fn finished(&self, run: u64, ok: bool, message: Message);
}

/// Starts the processes of script commands.
pub trait ScriptExecutor: Send + Sync {
    /// Runs it and returns what it printed. Polls `cancelled` and kills the process
    /// when it says so.
    fn execute(
        &self,
        spec: &ProcessSpec,
        limits: Limits,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<String, ExecError>;

    /// Starts it and does not wait.
    fn start(&self, spec: &ProcessSpec) -> Result<(), String>;

    /// Runs it and hands over what it prints as it prints it, up to `max_output`
    /// bytes. Takes as long as the process does, unless `cancelled` says stop.
    fn stream(
        &self,
        spec: &ProcessSpec,
        max_output: usize,
        on_output: &mut (dyn FnMut(StreamKind, &str) + Send),
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> RunEnd;
}

/// A folder of commands that could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandProblem {
    pub folder: String,
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct CommandSet {
    pub commands: Vec<ScriptCommand>,
    pub problems: Vec<CommandProblem>,
}

pub struct ScriptSource {
    set: RwLock<Arc<CommandSet>>,
    executor: Arc<dyn ScriptExecutor>,
    limits: Limits,
    /// Wait for the typing to pause before starting a process.
    debounce: Duration,
    /// Counts searches, so that a newer one can stop the one that is running.
    generation: AtomicU64,
    sink: RwLock<Option<Arc<dyn RunSink>>>,
    runs: Arc<Runs>,
}

/// The command that is running, if any. There is one at a time.
#[derive(Default)]
struct Runs {
    counter: AtomicU64,
    current: Mutex<Option<(u64, Arc<AtomicBool>)>>,
}

impl Runs {
    fn current(&self) -> std::sync::MutexGuard<'_, Option<(u64, Arc<AtomicBool>)>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Above every score a text match can reach.
const TOP: u32 = u32::MAX;

impl ScriptSource {
    pub fn new(executor: Arc<dyn ScriptExecutor>, limits: Limits, debounce: Duration) -> Self {
        Self {
            set: RwLock::new(Arc::new(CommandSet::default())),
            executor,
            limits,
            debounce,
            generation: AtomicU64::new(0),
            sink: RwLock::new(None),
            runs: Arc::new(Runs::default()),
        }
    }

    /// Where commands that show their output send it. Without one they run on
    /// their own, like commands that do not show it.
    pub fn show_output_in(&self, sink: Arc<dyn RunSink>) {
        *self.sink.write().unwrap_or_else(PoisonError::into_inner) = Some(sink);
    }

    /// Stops the command that is running, if there is one.
    pub fn cancel_run(&self) {
        if let Some((_, cancel)) = self.runs.current().as_ref() {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    pub fn is_running(&self) -> bool {
        self.runs.current().is_some()
    }

    pub fn replace(&self, set: CommandSet) {
        // The set is replaced as a whole, so it is consistent even after a panic.
        *self.set.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(set);
    }

    /// Starts a command. One that shows its output replaces the one that was
    /// running; the others go on their own.
    pub fn run(&self, command_id: &str, argument: &str) -> Result<(), String> {
        let set = self.set();
        let command = set
            .commands
            .iter()
            .find(|command| command.id == command_id)
            .ok_or("that command no longer exists")?;
        let spec = command.process(argument);
        let sink = self
            .sink
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(sink) = sink.filter(|_| command.show_output) else {
            return self.executor.start(&spec);
        };

        let run = self.runs.counter.fetch_add(1, Ordering::SeqCst) + 1;
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some((_, old)) = self.runs.current().replace((run, Arc::clone(&cancel))) {
            old.store(true, Ordering::SeqCst);
        }
        sink.started(run, &command.name);
        let (executor, runs) = (Arc::clone(&self.executor), Arc::clone(&self.runs));
        let (name, limit) = (command.name.clone(), self.limits.max_output);
        thread::spawn(move || {
            let end = executor.stream(
                &spec,
                limit,
                &mut |stream, text| sink.output(run, stream, text),
                &|| cancel.load(Ordering::SeqCst),
            );
            let mut current = runs.current();
            if current.as_ref().is_some_and(|(id, _)| *id == run) {
                *current = None;
            }
            drop(current);
            let (ok, message) = end_message(&end, &name, limit);
            sink.finished(run, ok, message);
        });
        Ok(())
    }

    fn set(&self) -> Arc<CommandSet> {
        Arc::clone(&self.set.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Waits until typing pauses. `false` when a newer search arrived meanwhile.
    fn settled(&self, generation: u64) -> bool {
        let start = Instant::now();
        while start.elapsed() < self.debounce {
            if self.generation.load(Ordering::SeqCst) != generation {
                return false;
            }
            thread::sleep(Duration::from_millis(5).min(self.debounce));
        }
        self.generation.load(Ordering::SeqCst) == generation
    }

    fn filter(&self, command: &ScriptCommand, argument: &str, generation: u64) -> Vec<Match> {
        if !self.settled(generation) {
            return Vec::new();
        }
        let cancelled = || self.generation.load(Ordering::SeqCst) != generation;
        let spec = command.process(argument);
        let output = self.executor.execute(&spec, self.limits, &cancelled);
        let failure = match output {
            Ok(text) => match parse_output(&text) {
                Ok(items) => return self.items(command, items),
                Err(detail) => (
                    Message::new("script.invalidOutput")
                        .with("name", &command.name)
                        .with("detail", &detail),
                    detail,
                ),
            },
            Err(ExecError::Cancelled) => return Vec::new(),
            Err(ExecError::TimedOut) => (
                Message::new("script.timedOut")
                    .with("name", &command.name)
                    .with("seconds", self.limits.timeout.as_secs_f64()),
                "timed out".into(),
            ),
            Err(ExecError::TooLarge) => (
                Message::new("script.tooLarge")
                    .with("name", &command.name)
                    .with("limit", format!("{} KB", self.limits.max_output / 1024)),
                "output too large".into(),
            ),
            Err(ExecError::Failed { code, detail }) => {
                let detail = if detail.is_empty() {
                    "no message".into()
                } else {
                    detail
                };
                (
                    Message::new("script.failed")
                        .with("name", &command.name)
                        .with("code", code.map_or("?".into(), |code| code.to_string()))
                        .with("detail", &detail),
                    detail,
                )
            }
            Err(ExecError::CannotStart(detail)) => (
                Message::new("script.cannotStart")
                    .with("name", &command.name)
                    .with("detail", &detail),
                detail,
            ),
        };
        vec![error_match(
            ResultId(format!("script:{}:error", command.id)),
            &command.name,
            failure.0,
            failure.1,
        )]
    }

    fn items(&self, command: &ScriptCommand, items: Vec<crate::domain::ScriptItem>) -> Vec<Match> {
        items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let mut entry = Entry::new(
                    ResultId(format!("script:{}:{index}", command.id)),
                    item.title,
                    EntryKind::Script,
                    item.action,
                );
                entry.subtitle = item.subtitle;
                let rank = u32::try_from(index).unwrap_or(u32::MAX);
                Match {
                    entry,
                    // The script decides the order.
                    score: Score(TOP - 1 - rank),
                }
            })
            .collect()
    }
}

fn end_message(end: &RunEnd, name: &str, limit: usize) -> (bool, Message) {
    let message = |key| Message::new(key).with("name", name);
    match end {
        RunEnd::Exited(Some(0)) => (true, message("run.succeeded")),
        RunEnd::Exited(code) => (
            false,
            message("run.failed").with("code", code.map_or("?".into(), |code| code.to_string())),
        ),
        RunEnd::Cancelled => (false, message("run.cancelled")),
        RunEnd::TooLarge => (
            false,
            message("run.tooLarge").with("limit", format!("{} KB", limit / 1024)),
        ),
        RunEnd::CannotStart(detail) => {
            (false, message("script.cannotStart").with("detail", detail))
        }
    }
}

fn error_match(id: ResultId, title: &str, reason: Message, detail: String) -> Match {
    let mut entry = Entry::new(
        id,
        title.into(),
        EntryKind::ScriptError,
        Action::Copy { text: detail },
    );
    entry.reason = Some(reason);
    Match {
        entry,
        score: Score(TOP),
    }
}

/// Above the idle entries of Zas itself, so the user's own commands come first.
const IDLE: u32 = 20;
/// A suggestion has to look like what was typed: prefix, word or substring.
const MIN_FIT: u32 = 2000;

/// The commands to offer for what is typed: all of them while nothing is, the ones
/// whose name or keyword fits otherwise. Picking one types its keyword.
fn suggestions(set: &CommandSet, query: &str) -> Vec<Match> {
    set.commands
        .iter()
        .filter_map(|command| {
            let score = if query.trim().is_empty() {
                Score(IDLE)
            } else {
                // Letters spread over the name would offer every command for any query.
                match_score(query, &command.name)
                    .max(match_score(query, &command.keyword))
                    .filter(|score| score.0 >= MIN_FIT)?
            };
            let mut entry = Entry::new(
                ResultId(format!("keyword:{}", command.id)),
                command.name.clone(),
                EntryKind::Keyword,
                Action::Complete {
                    text: format!("{} ", command.keyword),
                },
            );
            entry.badge = Some(command.keyword.clone());
            match &command.description {
                Some(description) => entry.subtitle = Some(description.clone()),
                None => {
                    entry.hint = Some(Message::new("keyword.use").with("keyword", &command.keyword))
                }
            }
            Some(Match { entry, score })
        })
        .collect()
}

/// The command a query is addressed to, and the rest of the query. The keyword
/// counts once a space follows it, so that typing "pr" still finds "Printers".
fn addressed<'a>(set: &'a CommandSet, query: &'a str) -> Option<(&'a ScriptCommand, &'a str)> {
    let (word, rest) = query.trim_start().split_once(char::is_whitespace)?;
    let word = normalize(word);
    let command = set
        .commands
        .iter()
        .find(|command| command.keyword == word)?;
    Some((command, rest.trim()))
}

impl SearchSource for ScriptSource {
    fn claims(&self, query: &str) -> bool {
        addressed(&self.set(), query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        // Every search, whatever it is for, ends the run of the one before.
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let set = self.set();
        let Some((command, argument)) = addressed(&set, query) else {
            // Not addressed to a command: offer the commands that fit what is typed.
            let mut found = suggestions(&set, query);
            // A command that did not load is found by the name of its folder.
            found.extend(
                set.problems
                    .iter()
                    .filter(|problem| match_score(query, &problem.folder).is_some())
                    .map(|problem| {
                        error_match(
                            ResultId(format!("script:{}:problem", problem.folder)),
                            &problem.folder,
                            Message::new("script.manifestInvalid")
                                .with("folder", &problem.folder)
                                .with("detail", &problem.detail),
                            problem.detail.clone(),
                        )
                    }),
            );
            return found;
        };
        match command.mode {
            Mode::Run => {
                let mut entry = Entry::new(
                    ResultId(format!("script:{}", command.id)),
                    command.name.clone(),
                    EntryKind::Script,
                    Action::RunScript {
                        command: command.id.clone(),
                        argument: argument.into(),
                        show_output: command.show_output,
                    },
                );
                entry.subtitle = Some(argument.to_string())
                    .filter(|argument| !argument.is_empty())
                    .or_else(|| command.description.clone());
                vec![Match {
                    entry,
                    score: Score(TOP),
                }]
            }
            Mode::Filter => self.filter(command, argument, generation),
        }
    }
}

/// Sends script actions to the scripts and every other action to the host.
pub struct ActionRouter {
    scripts: Arc<ScriptSource>,
    host: Box<dyn ActionRunner>,
}

impl ActionRouter {
    pub fn new(scripts: Arc<ScriptSource>, host: Box<dyn ActionRunner>) -> Self {
        Self { scripts, host }
    }
}

impl ActionRunner for ActionRouter {
    fn run(&self, action: &Action) -> Result<(), String> {
        match action {
            Action::RunScript {
                command, argument, ..
            } => self.scripts.run(command, argument),
            other => self.host.run(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    use super::*;

    type Reply = Box<dyn Fn(&(dyn Fn() -> bool + Sync)) -> Result<String, ExecError> + Send + Sync>;

    type Streamer = Box<
        dyn Fn(&mut (dyn FnMut(StreamKind, &str) + Send), &(dyn Fn() -> bool + Sync)) -> RunEnd
            + Send
            + Sync,
    >;

    struct Fake {
        reply: Reply,
        streamer: Streamer,
        specs: Mutex<Vec<ProcessSpec>>,
        started: AtomicBool,
    }

    impl Fake {
        fn answering(text: &'static str) -> Arc<Self> {
            Self::with(Box::new(move |_| Ok(text.into())))
        }

        fn failing(error: ExecError) -> Arc<Self> {
            Self::with(Box::new(move |_| Err(error.clone())))
        }

        fn with(reply: Reply) -> Arc<Self> {
            Self::both(reply, Box::new(|_, _| RunEnd::Exited(Some(0))))
        }

        fn streaming(streamer: Streamer) -> Arc<Self> {
            Self::both(Box::new(|_| Ok(String::new())), streamer)
        }

        fn both(reply: Reply, streamer: Streamer) -> Arc<Self> {
            Arc::new(Self {
                reply,
                streamer,
                specs: Mutex::default(),
                started: AtomicBool::new(false),
            })
        }

        fn arguments(&self) -> Vec<String> {
            let specs = self.specs.lock().unwrap();
            specs
                .iter()
                .filter_map(|spec| spec.args.last().cloned())
                .collect()
        }
    }

    impl ScriptExecutor for Fake {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _limits: Limits,
            cancelled: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            self.specs.lock().unwrap().push(spec.clone());
            self.started.store(true, Ordering::SeqCst);
            (self.reply)(cancelled)
        }

        fn start(&self, spec: &ProcessSpec) -> Result<(), String> {
            self.specs.lock().unwrap().push(spec.clone());
            Ok(())
        }

        fn stream(
            &self,
            spec: &ProcessSpec,
            _max_output: usize,
            on_output: &mut (dyn FnMut(StreamKind, &str) + Send),
            cancelled: &(dyn Fn() -> bool + Sync),
        ) -> RunEnd {
            self.specs.lock().unwrap().push(spec.clone());
            self.started.store(true, Ordering::SeqCst);
            (self.streamer)(on_output, cancelled)
        }
    }

    /// Writes down what a command that shows its output sends.
    #[derive(Default)]
    struct Recorder {
        events: Mutex<Vec<String>>,
        messages: Mutex<Vec<Message>>,
    }

    impl Recorder {
        fn events(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }

        /// Waits for `count` events, or fails after a few seconds.
        fn wait_for(&self, count: usize) -> Vec<String> {
            let start = Instant::now();
            while self.events().len() < count {
                assert!(
                    start.elapsed() < Duration::from_secs(5),
                    "{:?}",
                    self.events()
                );
                thread::sleep(Duration::from_millis(2));
            }
            self.events()
        }
    }

    impl RunSink for Recorder {
        fn started(&self, run: u64, name: &str) {
            self.events
                .lock()
                .unwrap()
                .push(format!("started {run} {name}"));
        }

        fn output(&self, run: u64, stream: StreamKind, text: &str) {
            let kind = if stream == StreamKind::Out {
                "out"
            } else {
                "err"
            };
            self.events
                .lock()
                .unwrap()
                .push(format!("{kind} {run} {text}"));
        }

        fn finished(&self, run: u64, ok: bool, message: Message) {
            let line = format!("finished {run} {ok} {}", message.key);
            self.messages.lock().unwrap().push(message);
            self.events.lock().unwrap().push(line);
        }
    }

    fn command(id: &str, keyword: &str, mode: &str) -> ScriptCommand {
        command_with(id, keyword, mode, "")
    }

    fn command_with(id: &str, keyword: &str, mode: &str, extra: &str) -> ScriptCommand {
        ScriptCommand::from_manifest(
            id,
            Path::new("/cmds"),
            &format!("name = 'Command {id}'\nkeyword = '{keyword}'\nmode = '{mode}'\nrun = 'go.py'\ndescription = 'Does {id}'\n{extra}"),
        )
        .unwrap()
    }

    fn source(executor: &Arc<Fake>, commands: Vec<ScriptCommand>) -> ScriptSource {
        let source = ScriptSource::new(
            Arc::clone(executor) as Arc<dyn ScriptExecutor>,
            Limits::DEFAULT,
            Duration::ZERO,
        );
        source.replace(CommandSet {
            commands,
            problems: vec![CommandProblem {
                folder: "broken-one".into(),
                detail: "keyword must be one word".into(),
            }],
        });
        source
    }

    /// A message nobody wrote a text for would be shown as its key.
    fn assert_every_language_has(message: &Message) {
        for locale in crate::domain::Locale::ALL {
            let text = crate::application::translate(locale, message);
            assert_ne!(text, message.key, "{locale:?}");
            assert!(!text.contains("{{"), "{locale:?}: {text}");
        }
    }

    const TWO_ITEMS: &str = r#"{"version":1,"items":[
        {"title":"First","subtitle":"one","action":{"type":"copy","value":"1"}},
        {"title":"Second","action":{"type":"open_url","value":"https://example.com"}}]}"#;

    #[test]
    fn the_keyword_counts_once_a_space_follows_it() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(&executor, vec![command("pr", "PR", "filter")]);
        assert!(!source.claims("pr"));
        assert!(!source.claims("print"));
        assert!(!source.claims("other thing"));
        assert!(source.claims("pr "));
        assert!(source.claims("  Pr   latest"));
        assert!(executor.specs.lock().unwrap().is_empty());
    }

    #[test]
    fn lists_what_the_script_prints_in_its_order() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        let mut found = source.search("pr  my query ");
        assert_eq!(executor.arguments(), ["my query"]);
        found.sort_by_key(|m| std::cmp::Reverse(m.score));
        let titles: Vec<_> = found.iter().map(|m| m.entry.title.as_str()).collect();
        assert_eq!(titles, ["First", "Second"]);
        assert_eq!(found[0].entry.subtitle.as_deref(), Some("one"));
        assert_eq!(found[0].entry.kind, EntryKind::Script);
        assert_eq!(found[0].entry.action, Action::Copy { text: "1".into() });
        assert_eq!(found[0].entry.id, ResultId("script:pr:0".into()));
    }

    #[test]
    fn an_empty_query_still_reaches_the_script() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        source.search("pr ");
        assert_eq!(executor.arguments(), [""]);
    }

    #[test]
    fn other_queries_do_not_start_a_process() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        assert!(source.search("paint").is_empty());
        // The keyword alone only suggests the command: picking it types the keyword.
        let found = source.search("pr");
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].entry.action,
            Action::Complete { text: "pr ".into() }
        );
        assert_eq!(found[0].entry.badge.as_deref(), Some("pr"));
        assert!(executor.specs.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failure_becomes_one_result_with_the_reason() {
        let cases = [
            (ExecError::TimedOut, "script.timedOut", "timed out"),
            (ExecError::TooLarge, "script.tooLarge", "output too large"),
            (
                ExecError::Failed {
                    code: Some(3),
                    detail: "boom".into(),
                },
                "script.failed",
                "boom",
            ),
            (
                ExecError::Failed {
                    code: None,
                    detail: String::new(),
                },
                "script.failed",
                "no message",
            ),
            (
                ExecError::CannotStart("not found".into()),
                "script.cannotStart",
                "not found",
            ),
        ];
        for (error, key, copied) in cases {
            let executor = Fake::failing(error.clone());
            let source = source(&executor, vec![command("pr", "pr", "filter")]);
            let found = source.search("pr x");
            assert_eq!(found.len(), 1, "{error:?}");
            let entry = &found[0].entry;
            assert_eq!(entry.kind, EntryKind::ScriptError);
            assert_eq!(entry.reason.as_ref().unwrap().key, key);
            assert_every_language_has(entry.reason.as_ref().unwrap());
            assert_eq!(
                entry.action,
                Action::Copy {
                    text: copied.into()
                }
            );
            assert_eq!(found[0].score, Score(TOP));
        }
    }

    #[test]
    fn output_that_is_not_the_protocol_becomes_an_error_result() {
        let executor = Fake::answering("hello world");
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        let found = source.search("pr x");
        let reason = found[0].entry.reason.as_ref().unwrap();
        assert_eq!(reason.key, "script.invalidOutput");
        assert_every_language_has(reason);
        assert!(reason.params.iter().any(|(name, _)| *name == "detail"));
    }

    #[test]
    fn a_cancelled_run_shows_nothing() {
        let executor = Fake::failing(ExecError::Cancelled);
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        assert!(source.search("pr x").is_empty());
    }

    #[test]
    fn the_next_search_stops_the_one_that_is_running() {
        let executor = Fake::with(Box::new(|cancelled| {
            while !cancelled() {
                thread::sleep(Duration::from_millis(1));
            }
            Err(ExecError::Cancelled)
        }));
        let source = Arc::new(source(&executor, vec![command("pr", "pr", "filter")]));
        let running = {
            let source = Arc::clone(&source);
            thread::spawn(move || source.search("pr slow"))
        };
        while !executor.started.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(1));
        }
        // Not even a query for another source may leave the old run alive.
        assert!(source.search("paint").is_empty());
        assert!(running.join().unwrap().is_empty());
    }

    #[test]
    fn typing_on_does_not_start_a_process_for_every_letter() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = Arc::new(ScriptSource::new(
            Arc::clone(&executor) as Arc<dyn ScriptExecutor>,
            Limits::DEFAULT,
            Duration::from_millis(80),
        ));
        source.replace(CommandSet {
            commands: vec![command("pr", "pr", "filter")],
            problems: vec![],
        });
        let first = {
            let source = Arc::clone(&source);
            thread::spawn(move || source.search("pr a"))
        };
        thread::sleep(Duration::from_millis(20));
        assert_eq!(source.search("pr ab").len(), 2);
        assert!(first.join().unwrap().is_empty());
        assert_eq!(executor.arguments(), ["ab"]);
    }

    #[test]
    fn a_run_command_offers_itself_without_starting_anything() {
        let executor = Fake::answering("");
        let source = source(&executor, vec![command("note", "note", "run")]);
        let found = source.search("note buy milk");
        assert_eq!(found.len(), 1);
        assert!(executor.specs.lock().unwrap().is_empty());
        assert_eq!(found[0].entry.title, "Command note");
        assert_eq!(found[0].entry.subtitle.as_deref(), Some("buy milk"));
        assert_eq!(
            found[0].entry.action,
            Action::RunScript {
                command: "note".into(),
                argument: "buy milk".into(),
                show_output: true
            }
        );
        let described = source.search("note ");
        assert_eq!(described[0].entry.subtitle.as_deref(), Some("Does note"));
    }

    #[test]
    fn running_starts_the_process_with_the_argument() {
        let executor = Fake::answering("");
        let source = Arc::new(source(&executor, vec![command("note", "note", "run")]));
        let router = ActionRouter::new(Arc::clone(&source), Box::new(NoHost));
        let action = Action::RunScript {
            command: "note".into(),
            argument: "buy milk".into(),
            show_output: true,
        };
        assert_eq!(router.run(&action), Ok(()));
        assert_eq!(executor.arguments(), ["buy milk"]);
        let gone = Action::RunScript {
            command: "deleted".into(),
            argument: String::new(),
            show_output: true,
        };
        assert!(router.run(&gone).is_err());
    }

    struct NoHost;

    impl ActionRunner for NoHost {
        fn run(&self, action: &Action) -> Result<(), String> {
            Err(format!("host: {action:?}"))
        }
    }

    #[test]
    fn other_actions_go_to_the_host() {
        let executor = Fake::answering("");
        let source = Arc::new(source(&executor, vec![]));
        let router = ActionRouter::new(source, Box::new(NoHost));
        let error = router.run(&Action::Copy { text: "x".into() }).unwrap_err();
        assert!(error.starts_with("host:"));
    }

    #[test]
    fn typing_part_of_a_command_suggests_it_and_nothing_else() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(
            &executor,
            vec![
                command("pr", "pr", "filter"),
                command("note", "note", "run"),
            ],
        );
        let titles = |query: &str| {
            let mut found = source.search(query);
            found.sort_by_key(|m| std::cmp::Reverse(m.score));
            found.into_iter().map(|m| m.entry.title).collect::<Vec<_>>()
        };
        // Nothing typed: every command, so the user can see what there is.
        assert_eq!(titles("").len(), 2);
        assert_eq!(titles("not"), ["Command note"]);
        assert_eq!(titles("Comm").len(), 2);
        // Letters spread over a name are not a fit.
        assert!(titles("cmn").is_empty());
        assert!(titles("zzz").is_empty());
        assert!(executor.specs.lock().unwrap().is_empty());
    }

    #[test]
    fn a_command_without_a_description_says_how_to_use_it() {
        let executor = Fake::answering("");
        let source = source(&executor, vec![command("pr", "pr", "filter")]);
        let entry = &source.search("")[0].entry;
        // `command` always writes a description, so this one has it.
        assert_eq!(entry.subtitle.as_deref(), Some("Does pr"));
        let bare = ScriptCommand::from_manifest(
            "bare",
            Path::new("/cmds"),
            "keyword = 'bare'\nrun = 'go.py'",
        )
        .unwrap();
        let set = CommandSet {
            commands: vec![bare],
            problems: vec![],
        };
        let entry = &suggestions(&set, "")[0].entry;
        assert_eq!(entry.hint.as_ref().unwrap().key, "keyword.use");
        assert_every_language_has(entry.hint.as_ref().unwrap());
    }

    #[test]
    fn a_command_that_did_not_load_is_found_by_its_folder() {
        let executor = Fake::answering(TWO_ITEMS);
        let source = source(&executor, vec![]);
        let found = source.search("broken");
        assert_eq!(found.len(), 1);
        let reason = found[0].entry.reason.as_ref().unwrap();
        assert_eq!(reason.key, "script.manifestInvalid");
        assert_every_language_has(reason);
        assert!(source.search("zzz").is_empty());
        assert!(source.search("").is_empty());
    }

    fn run_source(executor: &Arc<Fake>, extra: &str) -> (Arc<ScriptSource>, Arc<Recorder>) {
        let source = Arc::new(source(
            executor,
            vec![command_with("note", "note", "run", extra)],
        ));
        let sink = Arc::new(Recorder::default());
        source.show_output_in(Arc::clone(&sink) as Arc<dyn RunSink>);
        (source, sink)
    }

    #[test]
    fn a_command_shows_what_it_prints_and_how_it_ended() {
        let executor = Fake::streaming(Box::new(|out, _| {
            out(StreamKind::Out, "hello\n");
            out(StreamKind::Err, "careful\n");
            RunEnd::Exited(Some(0))
        }));
        let (source, sink) = run_source(&executor, "");
        source.run("note", "buy milk").unwrap();
        assert_eq!(
            sink.wait_for(4),
            [
                "started 1 Command note",
                "out 1 hello\n",
                "err 1 careful\n",
                "finished 1 true run.succeeded"
            ]
        );
        assert_eq!(executor.arguments(), ["buy milk"]);
        assert!(!source.is_running());
        assert_every_language_has(&sink.messages.lock().unwrap()[0]);
    }

    #[test]
    fn a_failing_exit_code_is_reported_as_a_failure() {
        for (end, key) in [
            (RunEnd::Exited(Some(3)), "run.failed"),
            (RunEnd::Exited(None), "run.failed"),
            (RunEnd::TooLarge, "run.tooLarge"),
            (RunEnd::CannotStart("nope".into()), "script.cannotStart"),
        ] {
            let reply = end.clone();
            let executor = Fake::streaming(Box::new(move |_, _| reply.clone()));
            let (source, sink) = run_source(&executor, "");
            source.run("note", "").unwrap();
            let events = sink.wait_for(2);
            assert_eq!(events[1], format!("finished 1 false {key}"), "{end:?}");
            assert_every_language_has(&sink.messages.lock().unwrap()[0]);
        }
    }

    fn until_stopped() -> Streamer {
        Box::new(|out, cancelled| {
            out(StreamKind::Out, "working\n");
            while !cancelled() {
                thread::sleep(Duration::from_millis(1));
            }
            RunEnd::Cancelled
        })
    }

    #[test]
    fn a_running_command_can_be_stopped() {
        let executor = Fake::streaming(until_stopped());
        let (source, sink) = run_source(&executor, "");
        source.run("note", "").unwrap();
        sink.wait_for(2);
        assert!(source.is_running());
        source.cancel_run();
        let events = sink.wait_for(3);
        assert_eq!(events[2], "finished 1 false run.cancelled");
        assert!(!source.is_running());
    }

    #[test]
    fn a_new_command_replaces_the_one_that_was_running() {
        let executor = Fake::streaming(until_stopped());
        let (source, sink) = run_source(&executor, "");
        source.run("note", "first").unwrap();
        sink.wait_for(2);
        source.run("note", "second").unwrap();
        let events = sink.wait_for(5);
        // Each word carries the number of its own run.
        assert!(
            events.contains(&"finished 1 false run.cancelled".to_string()),
            "{events:?}"
        );
        assert!(
            events.contains(&"started 2 Command note".to_string()),
            "{events:?}"
        );
        // The first one ending does not end the second.
        assert!(source.is_running());
        source.cancel_run();
        sink.wait_for(6);
    }

    #[test]
    fn a_command_that_hides_its_output_runs_on_its_own() {
        let executor = Fake::answering("");
        let (source, sink) = run_source(&executor, "show_output = false");
        let found = source.search("note x");
        assert!(!found[0].entry.action.keeps_window_open());
        source.run("note", "x").unwrap();
        assert_eq!(executor.arguments(), ["x"]);
        assert!(sink.events().is_empty());
        assert!(!source.is_running());
    }

    #[test]
    fn a_command_that_shows_its_output_keeps_the_launcher_open() {
        let executor = Fake::answering("");
        let (source, _sink) = run_source(&executor, "");
        assert!(source.search("note x")[0].entry.action.keeps_window_open());
    }

    #[test]
    fn without_a_place_to_show_the_output_the_command_still_runs() {
        let executor = Fake::answering("");
        let source = source(&executor, vec![command("note", "note", "run")]);
        source.run("note", "x").unwrap();
        assert_eq!(executor.arguments(), ["x"]);
    }
}
