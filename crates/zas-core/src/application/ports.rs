//! `port 8000`: what listens on a port, in Windows and in WSL.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::{Limits, Match, ProjectScanner, ScriptExecutor, SearchSource};
use crate::domain::{
    dedupe, parse_netstat, parse_ss, parse_tasklist, Action, Entry, EntryKind, Listener, Message,
    Origin, ProcessSpec, ResultId, Score,
};

const WORDS: [&str; 4] = ["port", "ports", "puerto", "puertos"];
const LIMITS: Limits = Limits {
    timeout: Duration::from_secs(5),
    max_output: 1024 * 1024,
};
/// Typing `port 80`, `port 800`, `port 8000` asks the system once.
const FRESH: Duration = Duration::from_secs(3);

pub struct PortSource {
    executor: Arc<dyn ScriptExecutor>,
    cache: Mutex<Option<(Instant, Vec<Listener>)>>,
}

impl PortSource {
    pub fn new(executor: Arc<dyn ScriptExecutor>) -> Self {
        Self {
            executor,
            cache: Mutex::new(None),
        }
    }

    fn run(&self, program: &str, args: &[&str]) -> Option<String> {
        let spec = ProcessSpec {
            program: program.into(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            cwd: PathBuf::from("."),
        };
        self.executor.execute(&spec, LIMITS, &|| false).ok()
    }

    fn scan(&self) -> Vec<Listener> {
        let mut found = Vec::new();
        if let Some(text) = self.run("netstat.exe", &["-ano", "-p", "TCP"]) {
            let names = self
                .run("tasklist.exe", &["/FO", "CSV", "/NH"])
                .map(|t| parse_tasklist(&t))
                .unwrap_or_default();
            found.extend(parse_netstat(&text).into_iter().map(|mut l| {
                l.process = l
                    .pid
                    .and_then(|pid| names.iter().find(|(p, _)| *p == pid))
                    .map(|(_, name)| name.clone());
                l
            }));
        }
        for distro in ProjectScanner::new(self.executor.as_ref())
            .distros()
            .unwrap_or_default()
        {
            if let Some(text) = self.run("wsl.exe", &["-d", &distro, "-e", "ss", "-ltnpH"]) {
                found.extend(parse_ss(&distro, &text));
            }
        }
        dedupe(found)
    }

    fn listeners(&self) -> Vec<Listener> {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, found)) = cache.as_ref() {
            if at.elapsed() < FRESH {
                return found.clone();
            }
        }
        let found = self.scan();
        *cache = Some((Instant::now(), found.clone()));
        found
    }
}

/// The text after the keyword, when the query starts with one.
fn wanted(query: &str) -> Option<&str> {
    let (word, rest) = query
        .trim_start()
        .split_once(char::is_whitespace)
        .unwrap_or((query.trim(), ""));
    WORDS
        .iter()
        .any(|w| w.eq_ignore_ascii_case(word))
        .then_some(rest.trim())
}

fn place(origin: &Origin) -> String {
    match origin {
        Origin::Windows => "Windows".into(),
        Origin::Wsl(distro) => distro.clone(),
    }
}

impl SearchSource for PortSource {
    fn claims(&self, query: &str) -> bool {
        wanted(query).is_some()
    }

    fn search(&self, query: &str) -> Vec<Match> {
        let Some(number) = wanted(query) else {
            return Vec::new();
        };
        let mut matches = Vec::new();
        for (rank, l) in self
            .listeners()
            .into_iter()
            .filter(|l| {
                l.port
                    .to_string()
                    .starts_with(number.trim_start_matches(':'))
            })
            .enumerate()
        {
            let name = l.process.clone().unwrap_or_else(|| "?".into());
            let owner = match l.pid {
                Some(pid) => format!("{name} · PID {pid} · {}", place(&l.origin)),
                None => format!("{} · {}", name, place(&l.origin)),
            };
            let id = format!(
                "port:{}:{}:{}",
                place(&l.origin),
                l.port,
                l.pid.unwrap_or(0)
            );
            let mut open = Entry::new(
                ResultId(id.clone()),
                format!(":{}", l.port),
                EntryKind::Port,
                Action::OpenUrl {
                    url: format!("http://localhost:{}", l.port),
                },
            );
            open.subtitle = Some(owner);
            open.badge = Some("⇄".into());
            let score = 9000 - u32::try_from(rank).unwrap_or(0).min(4000);
            matches.push(Match {
                entry: open,
                score: Score(score),
            });
            // Without a known owner there is nothing safe to stop.
            if let Some(pid) = l.pid {
                let mut stop = Entry::new(
                    ResultId(format!("{id}:stop")),
                    format!("stop :{}", l.port),
                    EntryKind::Port,
                    Action::StopProcess {
                        origin: l.origin.clone(),
                        pid,
                    },
                );
                stop.reason = Some(Message::new("port.stop").with("name", &name));
                stop.hint = Some(
                    Message::new("port.stopHint")
                        .with("port", l.port)
                        .with("pid", pid),
                );
                stop.badge = Some("✕".into());
                matches.push(Match {
                    entry: stop,
                    score: Score(score - 1),
                });
            }
        }
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{ExecError, RunEnd, StreamKind};

    struct System;

    impl ScriptExecutor for System {
        fn execute(
            &self,
            spec: &ProcessSpec,
            _: Limits,
            _: &(dyn Fn() -> bool + Sync),
        ) -> Result<String, ExecError> {
            Ok(match spec.program.as_str() {
                "netstat.exe" => "  TCP    0.0.0.0:8000   0.0.0.0:0   LISTENING   42\n  TCP  0.0.0.0:8080 0.0.0.0:0 LISTENING 0\n".into(),
                "tasklist.exe" => "\"node.exe\",\"42\",\"Console\"\n".into(),
                _ if spec.args[0] == "--list" => "Ubuntu\n".into(),
                _ => "LISTEN 0 1 0.0.0.0:8001 0.0.0.0:* users:((\"py\",pid=7,fd=3))\n".into(),
            })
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

    fn source() -> PortSource {
        PortSource::new(Arc::new(System))
    }

    #[test]
    fn only_the_keyword_claims_the_query() {
        let s = source();
        assert!(s.claims("port 80"));
        assert!(s.claims("puerto"));
        assert!(!s.claims("portable"));
        assert!(!s.claims("zas"));
    }

    #[test]
    fn a_number_narrows_the_ports() {
        let found = source().search("port 80");
        let titles: Vec<_> = found.iter().map(|m| m.entry.title.as_str()).collect();
        assert!(
            titles.contains(&":8000") && titles.contains(&":8001") && titles.contains(&":8080")
        );
        assert!(source()
            .search("port 8001")
            .iter()
            .all(|m| m.entry.title.contains("8001")));
    }

    #[test]
    fn a_known_owner_can_be_stopped_and_an_unknown_one_cannot() {
        let found = source().search("port 80");
        let stops = |port: &str| {
            found
                .iter()
                .filter(|m| matches!(m.entry.action, Action::StopProcess { .. }))
                .any(|m| m.entry.title == format!("stop :{port}"))
        };
        assert!(stops("8000"));
        assert!(stops("8001"));
        assert!(!stops("8080"));
    }
}
