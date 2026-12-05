//! Runs script processes with a time limit, an output limit and a way to stop them.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::application::{ExecError, Limits, RunEnd, ScriptExecutor, StreamKind};
use crate::domain::ProcessSpec;

/// How much of what a script says on stderr is kept for the error message.
const DETAIL_BYTES: usize = 400;
/// How often a running process is looked at.
const POLL: Duration = Duration::from_millis(5);
/// How long the readers get to finish once the process has ended.
const READER_GRACE: Duration = Duration::from_millis(500);

#[derive(Debug, Default, Clone, Copy)]
pub struct StdExecutor;

impl ScriptExecutor for StdExecutor {
    fn execute(
        &self,
        spec: &ProcessSpec,
        limits: Limits,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<String, ExecError> {
        let mut child = command(spec)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| ExecError::CannotStart(format!("{}: {error}", spec.program)))?;

        let too_large = Arc::new(AtomicBool::new(false));
        let stdout = child
            .stdout
            .take()
            .map(|pipe| read_in_background(pipe, limits.max_output, Some(Arc::clone(&too_large))));
        let stderr = child
            .stderr
            .take()
            .map(|pipe| read_in_background(pipe, DETAIL_BYTES, None));

        let deadline = Instant::now() + limits.timeout;
        let status = loop {
            if cancelled() {
                stop(&mut child);
                return Err(ExecError::Cancelled);
            }
            if too_large.load(Ordering::SeqCst) {
                stop(&mut child);
                return Err(ExecError::TooLarge);
            }
            if Instant::now() >= deadline {
                stop(&mut child);
                return Err(ExecError::TimedOut);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(POLL),
                Err(error) => {
                    stop(&mut child);
                    return Err(ExecError::CannotStart(error.to_string()));
                }
            }
        };

        let grace = Instant::now() + READER_GRACE;
        let output = stdout
            .map(|reader| reader.collect(grace))
            .unwrap_or_default();
        if too_large.load(Ordering::SeqCst) {
            return Err(ExecError::TooLarge);
        }
        if !status.success() {
            let detail = stderr
                .map(|reader| reader.collect(grace))
                .unwrap_or_default();
            return Err(ExecError::Failed {
                code: status.code(),
                detail: text_of(&detail).trim().to_string(),
            });
        }
        Ok(text_of(&output))
    }

    fn start(&self, spec: &ProcessSpec) -> Result<(), String> {
        let mut child = command(spec)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("{}: {error}", spec.program))?;
        // Reaps the process when it ends, however long that takes.
        thread::spawn(move || {
            if let Err(error) = child.wait() {
                eprintln!("Cannot wait for a command: {error}");
            }
        });
        Ok(())
    }

    fn stream(
        &self,
        spec: &ProcessSpec,
        max_output: usize,
        on_output: &mut (dyn FnMut(StreamKind, &str) + Send),
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> RunEnd {
        let mut child = match command(spec)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => return RunEnd::CannotStart(format!("{}: {error}", spec.program)),
        };
        let (send, receive) = mpsc::channel();
        if let Some(pipe) = child.stdout.take() {
            forward(pipe, StreamKind::Out, send.clone());
        }
        if let Some(pipe) = child.stderr.take() {
            forward(pipe, StreamKind::Err, send.clone());
        }
        // Without this the channel would never close.
        drop(send);

        let mut printed = 0;
        let mut show = |stream, text: String| -> bool {
            printed += text.len();
            if printed > max_output {
                return false;
            }
            on_output(stream, &text);
            true
        };
        let status = loop {
            if cancelled() {
                stop(&mut child);
                return RunEnd::Cancelled;
            }
            match receive.recv_timeout(POLL) {
                Ok((stream, text)) => {
                    if !show(stream, text) {
                        stop(&mut child);
                        return RunEnd::TooLarge;
                    }
                    // Keep reading while there is more, before looking at the process.
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => {}
                // Both pipes are closed but the process has not ended yet.
                Err(RecvTimeoutError::Disconnected) => thread::sleep(POLL),
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {}
                Err(error) => {
                    stop(&mut child);
                    return RunEnd::CannotStart(error.to_string());
                }
            }
        };
        // What it printed last may still be on its way. A program it started may
        // keep the pipes open, so this waits only a moment.
        let grace = Instant::now() + READER_GRACE;
        while let Ok((stream, text)) =
            receive.recv_timeout(grace.saturating_duration_since(Instant::now()))
        {
            if !show(stream, text) {
                return RunEnd::TooLarge;
            }
        }
        RunEnd::Exited(status.code())
    }
}

/// Sends what a pipe delivers, as text, until it closes.
fn forward(
    mut pipe: impl Read + Send + 'static,
    stream: StreamKind,
    send: mpsc::Sender<(StreamKind, String)>,
) {
    thread::spawn(move || {
        let mut chunker = Utf8Chunker::default();
        let mut chunk = [0u8; 4096];
        loop {
            let count = match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => count,
            };
            let text = chunker.push(&chunk[..count]);
            // The run may be over by now, and then nobody listens.
            if !text.is_empty() && send.send((stream, text)).is_err() {
                return;
            }
        }
        let rest = chunker.finish();
        if !rest.is_empty() {
            send.send((stream, rest)).ok();
        }
    });
}

/// Turns bytes into text without cutting a character in two when it arrives in
/// two reads. Bytes that are not text become a replacement character.
#[derive(Default)]
struct Utf8Chunker {
    pending: Vec<u8>,
}

impl Utf8Chunker {
    fn push(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut text = String::new();
        loop {
            match std::str::from_utf8(&self.pending) {
                Ok(valid) => {
                    text.push_str(valid);
                    self.pending.clear();
                    return text;
                }
                Err(error) => {
                    let valid = error.valid_up_to();
                    text.push_str(&String::from_utf8_lossy(&self.pending[..valid]));
                    match error.error_len() {
                        Some(bad) => {
                            text.push('\u{fffd}');
                            self.pending.drain(..valid + bad);
                        }
                        // The end of a character that has not arrived yet.
                        None => {
                            self.pending.drain(..valid);
                            return text;
                        }
                    }
                }
            }
        }
    }

    fn finish(self) -> String {
        String::from_utf8_lossy(&self.pending).into_owned()
    }
}

fn command(spec: &ProcessSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command.args(&spec.args).current_dir(&spec.cwd);
    hide_window(&mut command);
    command
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_window(_command: &mut Command) {}

/// What a pipe has delivered so far, filled by a thread of its own.
struct Reader {
    data: Arc<Mutex<Vec<u8>>>,
    finished: Receiver<()>,
}

impl Reader {
    /// What was read, once the pipe is closed or `until` has passed. A program the
    /// script started may keep the pipe open, and must not hold the answer back.
    fn collect(self, until: Instant) -> Vec<u8> {
        let wait = until.saturating_duration_since(Instant::now());
        // Either way, what arrived so far is what there is.
        self.finished.recv_timeout(wait).ok();
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Reads up to `limit` bytes, then keeps draining so the process never blocks on a
/// full pipe. Past the limit it raises `overflow`, when there is one, and stops.
fn read_in_background(
    mut pipe: impl Read + Send + 'static,
    limit: usize,
    overflow: Option<Arc<AtomicBool>>,
) -> Reader {
    let data = Arc::new(Mutex::new(Vec::new()));
    let (done, finished) = mpsc::channel();
    let kept = Arc::clone(&data);
    thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            let count = match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => count,
            };
            let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
            if kept.len() + count <= limit {
                kept.extend_from_slice(&chunk[..count]);
            } else if let Some(flag) = &overflow {
                flag.store(true, Ordering::SeqCst);
                break;
            } else {
                let room = limit.saturating_sub(kept.len());
                kept.extend_from_slice(&chunk[..room]);
            }
        }
        // Nobody listens any more when the run was cancelled.
        done.send(()).ok();
    });
    Reader { data, finished }
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Ends the process and what it started, then collects it.
fn stop(child: &mut Child) {
    kill_tree(child);
    if let Err(error) = child.kill() {
        // Already gone is the usual reason.
        if error.kind() != std::io::ErrorKind::InvalidInput {
            eprintln!("Cannot stop a command: {error}");
        }
    }
    if let Err(error) = child.wait() {
        eprintln!("Cannot collect a command: {error}");
    }
}

/// `py`, `cmd` and `wsl.exe` start the real program as a child of their own.
#[cfg(windows)]
fn kill_tree(child: &Child) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let outcome = Command::new("taskkill")
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if let Err(error) = outcome {
        eprintln!("Cannot stop the processes of a command: {error}");
    }
}

#[cfg(not(windows))]
fn kill_tree(_child: &Child) {}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[cfg(unix)]
    fn sh(script: &str) -> ProcessSpec {
        ProcessSpec {
            program: "sh".into(),
            args: vec!["-c".into(), script.into(), "sh".into()],
            cwd: PathBuf::from("."),
        }
    }

    fn limits(timeout_ms: u64, max_output: usize) -> Limits {
        Limits {
            timeout: Duration::from_millis(timeout_ms),
            max_output,
        }
    }

    fn never() -> bool {
        false
    }

    #[cfg(unix)]
    fn run(script: &str, limits: Limits) -> Result<String, ExecError> {
        StdExecutor.execute(&sh(script), limits, &never)
    }

    #[test]
    fn a_character_split_between_reads_stays_whole() {
        let bytes = "añ日🙂".as_bytes();
        for cut in 1..bytes.len() {
            let mut chunker = Utf8Chunker::default();
            let text = chunker.push(&bytes[..cut]) + &chunker.push(&bytes[cut..]);
            assert_eq!(text + &chunker.finish(), "añ日🙂", "cut at {cut}");
        }
    }

    #[test]
    fn bytes_that_are_not_text_become_a_replacement() {
        let mut chunker = Utf8Chunker::default();
        assert_eq!(chunker.push(b"a\xffb"), "a\u{fffd}b");
        // A character that never completes is not lost silently either.
        assert_eq!(chunker.push(&[0xe6, 0x97]), "");
        assert_eq!(chunker.finish(), "\u{fffd}");
    }

    /// Collects what `stream` hands over.
    #[cfg(unix)]
    fn streamed(
        script: &str,
        max: usize,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> (RunEnd, String, String) {
        let (mut out, mut err) = (String::new(), String::new());
        let end = StdExecutor.stream(
            &sh(script),
            max,
            &mut |stream, text| match stream {
                StreamKind::Out => out.push_str(text),
                StreamKind::Err => err.push_str(text),
            },
            cancelled,
        );
        (end, out, err)
    }

    #[cfg(unix)]
    #[test]
    fn streams_both_outputs_and_the_exit_code() {
        let (end, out, err) = streamed("echo one; echo oops >&2; echo two; exit 4", 1000, &never);
        assert_eq!(end, RunEnd::Exited(Some(4)));
        assert_eq!(out, "one\ntwo\n");
        assert_eq!(err, "oops\n");
    }

    #[cfg(unix)]
    #[test]
    fn the_output_arrives_while_the_script_still_runs() {
        let mut first_at = None;
        let start = Instant::now();
        let end = StdExecutor.stream(
            &sh("echo early; sleep 1; echo late"),
            1000,
            &mut |_, text| {
                if text.contains("early") {
                    first_at = Some(start.elapsed());
                }
            },
            &never,
        );
        assert_eq!(end, RunEnd::Exited(Some(0)));
        assert!(
            first_at.unwrap() < Duration::from_millis(700),
            "{first_at:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_long_running_script_is_not_cut_by_a_timeout() {
        let (end, out, _) = streamed("sleep 3; echo done", 1000, &never);
        assert_eq!((end, out.as_str()), (RunEnd::Exited(Some(0)), "done\n"));
    }

    #[cfg(unix)]
    #[test]
    fn can_be_stopped_while_it_prints() {
        let polls = AtomicUsize::new(0);
        let cancelled = || polls.fetch_add(1, Ordering::SeqCst) > 30;
        let start = Instant::now();
        let (end, out, _) = streamed(
            "while true; do echo tick; sleep 0.05; done",
            100_000,
            &cancelled,
        );
        assert_eq!(end, RunEnd::Cancelled);
        assert!(out.contains("tick"));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn stops_a_script_that_prints_past_the_limit() {
        let (end, out, _) = streamed("yes", 2048, &never);
        assert_eq!(end, RunEnd::TooLarge);
        assert!(out.len() <= 2048);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_there_is_reported_when_streaming() {
        let spec = ProcessSpec {
            program: "zas-no-such-program".into(),
            args: vec![],
            cwd: PathBuf::from("."),
        };
        let end = StdExecutor.stream(&spec, 100, &mut |_, _| {}, &never);
        assert!(matches!(end, RunEnd::CannotStart(text) if text.contains("zas-no-such")));
    }

    #[cfg(unix)]
    #[test]
    fn returns_what_the_script_printed() {
        assert_eq!(run("printf 'héllo'", limits(2000, 100)), Ok("héllo".into()));
    }

    #[cfg(unix)]
    #[test]
    fn the_query_arrives_as_one_untouched_argument() {
        let mut spec = sh("printf '%s|' \"$#\" \"$1\"");
        let nasty = "a b; echo pwned $(id) `id` \"q\" 'r' *";
        spec.args.push(nasty.into());
        let output = StdExecutor.execute(&spec, limits(2000, 1000), &never);
        assert_eq!(output, Ok(format!("1|{nasty}|")));
    }

    #[cfg(unix)]
    #[test]
    fn an_empty_argument_is_still_passed() {
        let mut spec = sh("printf '%s' \"$#\"");
        spec.args.push(String::new());
        assert_eq!(
            StdExecutor.execute(&spec, limits(2000, 1000), &never),
            Ok("1".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_failure_carries_the_code_and_what_it_said() {
        assert_eq!(
            run(
                "echo 'it broke' >&2; echo ignored; exit 3",
                limits(2000, 100)
            ),
            Err(ExecError::Failed {
                code: Some(3),
                detail: "it broke".into()
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_long_complaint_is_cut() {
        let Err(ExecError::Failed { detail, .. }) = run(
            "head -c 5000 /dev/zero | tr '\\0' x >&2; exit 1",
            limits(2000, 100),
        ) else {
            panic!("expected a failure");
        };
        assert_eq!(detail.len(), DETAIL_BYTES);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_is_not_there_cannot_start() {
        let spec = ProcessSpec {
            program: "zas-no-such-program".into(),
            args: vec![],
            cwd: PathBuf::from("."),
        };
        let error = StdExecutor.execute(&spec, limits(2000, 100), &never);
        assert!(matches!(error, Err(ExecError::CannotStart(text)) if text.contains("zas-no-such")));
    }

    #[cfg(unix)]
    #[test]
    fn stops_a_script_that_takes_too_long() {
        let start = Instant::now();
        assert_eq!(run("sleep 30", limits(150, 100)), Err(ExecError::TimedOut));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn stops_a_script_that_prints_too_much() {
        let start = Instant::now();
        // `yes` never ends on its own.
        assert_eq!(run("yes", limits(10_000, 2048)), Err(ExecError::TooLarge));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn output_exactly_at_the_limit_is_fine() {
        assert_eq!(run("printf 12345", limits(2000, 5)), Ok("12345".into()));
        assert_eq!(
            run("printf 123456", limits(2000, 5)),
            Err(ExecError::TooLarge)
        );
    }

    #[cfg(unix)]
    #[test]
    fn stops_when_asked() {
        let polls = AtomicUsize::new(0);
        let cancelled = || polls.fetch_add(1, Ordering::SeqCst) > 5;
        let start = Instant::now();
        let outcome = StdExecutor.execute(&sh("sleep 30"), limits(10_000, 100), &cancelled);
        assert_eq!(outcome, Err(ExecError::Cancelled));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_left_in_the_background_does_not_hold_the_answer() {
        let start = Instant::now();
        // The child keeps stdout open for 3 s after the script itself is done.
        let outcome = run("(sleep 3) & printf done", limits(5000, 100));
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "{:?}",
            start.elapsed()
        );
        assert_eq!(outcome, Ok("done".into()));
    }

    #[cfg(unix)]
    #[test]
    fn starting_does_not_wait() {
        let start = Instant::now();
        assert_eq!(StdExecutor.start(&sh("sleep 2")), Ok(()));
        assert!(start.elapsed() < Duration::from_millis(500));
        let missing = ProcessSpec {
            program: "zas-no-such-program".into(),
            args: vec![],
            cwd: PathBuf::from("."),
        };
        assert!(StdExecutor.start(&missing).is_err());
    }

    /// The same behaviours with `cmd`, which is what Windows has.
    #[cfg(windows)]
    mod windows {
        use super::*;

        fn cmd(script: &str) -> ProcessSpec {
            ProcessSpec {
                program: "cmd".into(),
                args: vec!["/c".into(), script.into()],
                cwd: PathBuf::from("."),
            }
        }

        fn run(script: &str, limits: Limits) -> Result<String, ExecError> {
            StdExecutor.execute(&cmd(script), limits, &never)
        }

        const SLEEP: &str = "ping -n 30 127.0.0.1 >nul";

        #[test]
        fn returns_what_the_script_printed() {
            assert_eq!(run("echo hello", limits(5000, 100)), Ok("hello\r\n".into()));
        }

        #[test]
        fn a_failure_carries_the_code_and_what_it_said() {
            assert_eq!(
                run("echo it broke 1>&2 & exit /b 3", limits(5000, 100)),
                Err(ExecError::Failed {
                    code: Some(3),
                    detail: "it broke".into()
                })
            );
        }

        #[test]
        fn stops_a_script_and_what_it_started() {
            let start = Instant::now();
            assert_eq!(run(SLEEP, limits(300, 100)), Err(ExecError::TimedOut));
            assert!(start.elapsed() < Duration::from_secs(5));
        }

        #[test]
        fn stops_a_script_that_prints_too_much() {
            let start = Instant::now();
            let script = "for /l %i in (1,1,500000) do @echo xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
            assert_eq!(run(script, limits(20_000, 2048)), Err(ExecError::TooLarge));
            assert!(start.elapsed() < Duration::from_secs(10));
        }

        #[test]
        fn stops_when_asked() {
            let start = Instant::now();
            let polls = std::sync::atomic::AtomicUsize::new(0);
            let cancelled = || polls.fetch_add(1, Ordering::SeqCst) > 20;
            let outcome = StdExecutor.execute(&cmd(SLEEP), limits(20_000, 100), &cancelled);
            assert_eq!(outcome, Err(ExecError::Cancelled));
            assert!(start.elapsed() < Duration::from_secs(5));
        }

        #[test]
        fn streams_the_output_and_the_exit_code() {
            let (mut out, mut err) = (String::new(), String::new());
            let end = StdExecutor.stream(
                &cmd("echo hi & echo bad 1>&2 & exit /b 2"),
                1000,
                &mut |stream, text| match stream {
                    StreamKind::Out => out.push_str(text),
                    StreamKind::Err => err.push_str(text),
                },
                &never,
            );
            assert_eq!(end, RunEnd::Exited(Some(2)));
            assert_eq!((out.trim(), err.trim()), ("hi", "bad"));
        }

        #[test]
        fn a_streaming_command_stops_when_asked() {
            let start = Instant::now();
            let polls = std::sync::atomic::AtomicUsize::new(0);
            let cancelled = || polls.fetch_add(1, Ordering::SeqCst) > 20;
            let end = StdExecutor.stream(&cmd(SLEEP), 1000, &mut |_, _| {}, &cancelled);
            assert_eq!(end, RunEnd::Cancelled);
            assert!(start.elapsed() < Duration::from_secs(5));
        }

        #[test]
        fn starting_does_not_wait() {
            let start = Instant::now();
            assert_eq!(StdExecutor.start(&cmd(SLEEP)), Ok(()));
            assert!(start.elapsed() < Duration::from_millis(500));
        }
    }
}
