//! TCP ports that something is listening on, in Windows and in WSL.

use std::collections::BTreeSet;

use super::ProcessSpec;
use std::path::PathBuf;

/// Where the process that owns a port runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Windows,
    Wsl(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Listener {
    pub port: u16,
    /// Unknown when the system does not say without elevation (Docker's proxies).
    pub pid: Option<u32>,
    pub process: Option<String>,
    pub origin: Origin,
}

/// `netstat -ano -p TCP`. A listening socket is the one whose remote port is 0:
/// the word for the state changes with the language of Windows, this does not.
pub fn parse_netstat(text: &str) -> Vec<Listener> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 5 || !f[0].eq_ignore_ascii_case("TCP") || port_of(f[2]) != Some(0) {
                return None;
            }
            Some(Listener {
                port: port_of(f[1]).filter(|p| *p != 0)?,
                pid: f[4].parse().ok().filter(|p| *p != 0),
                process: None,
                origin: Origin::Windows,
            })
        })
        .collect()
}

/// `tasklist /FO CSV /NH`: `"name.exe","pid",...`.
pub fn parse_tasklist(text: &str) -> Vec<(u32, String)> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.trim().trim_matches('"').split("\",\"");
            let name = fields.next()?;
            let pid = fields.next()?.parse().ok()?;
            Some((pid, name.to_owned()))
        })
        .collect()
}

/// `ss -ltnpH`.
pub fn parse_ss(distro: &str, text: &str) -> Vec<Listener> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.first() != Some(&"LISTEN") || f.len() < 5 {
                return None;
            }
            let users = f.get(5).copied().unwrap_or("");
            let process = users
                .split_once("((\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(name, _)| name.to_owned());
            let pid = users
                .split_once("pid=")
                .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
                .and_then(|n| n.parse().ok());
            Some(Listener {
                port: port_of(f[3]).filter(|p| *p != 0)?,
                pid,
                process,
                origin: Origin::Wsl(distro.to_owned()),
            })
        })
        .collect()
}

/// The port of `address:port` or `[v6]:port`.
fn port_of(address: &str) -> Option<u16> {
    address.rsplit_once(':')?.1.parse().ok()
}

/// One entry per port, process and place: a server listening on IPv4 and IPv6 is
/// still one server.
pub fn dedupe(listeners: Vec<Listener>) -> Vec<Listener> {
    let unique: BTreeSet<_> = listeners.into_iter().collect();
    unique.into_iter().collect()
}

/// The process that stops `pid`, with the pid as a separate argument.
pub fn stop_spec(origin: &Origin, pid: u32) -> Result<ProcessSpec, String> {
    if pid <= 4 {
        return Err("that process cannot be stopped".into());
    }
    let (program, args) = match origin {
        Origin::Windows => (
            "taskkill.exe",
            vec!["/PID".to_owned(), pid.to_string(), "/T".into(), "/F".into()],
        ),
        Origin::Wsl(distro) => {
            if !super::is_safe_distro(distro) {
                return Err("that process cannot be stopped".into());
            }
            (
                "wsl.exe",
                vec![
                    "-d".into(),
                    distro.clone(),
                    "-e".into(),
                    "kill".into(),
                    pid.to_string(),
                ],
            )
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

    const NETSTAT: &str = "
Conexiones activas

  Proto  Direccion local          Direccion remota        Estado           PID
  TCP    0.0.0.0:135            0.0.0.0:0              ESCUCHANDO      1720
  TCP    [::]:8000              [::]:0                 ESCUCHANDO      4242
  TCP    127.0.0.1:50000        127.0.0.1:8000         ESTABLISHED     99
  UDP    0.0.0.0:5353           *:*                                    7
";

    #[test]
    fn netstat_listeners_are_found_in_any_language() {
        let found = parse_netstat(NETSTAT);
        let ports: Vec<u16> = found.iter().map(|l| l.port).collect();
        assert_eq!(ports, [135, 8000]);
        assert_eq!(found[1].pid, Some(4242));
    }

    #[test]
    fn tasklist_names_by_pid() {
        let text = "\"node.exe\",\"4242\",\"Console\",\"1\",\"50.000 KB\"\r\n";
        assert_eq!(parse_tasklist(text), [(4242, "node.exe".to_owned())]);
    }

    #[test]
    fn ss_gives_the_process_when_it_is_visible() {
        let text = "LISTEN 0 511 0.0.0.0:3000 0.0.0.0:* users:((\"node\",pid=123,fd=19))\n\
                    LISTEN 0 4096 *:5432 *:*\n";
        let found = parse_ss("Ubuntu", text);
        assert_eq!(found[0].process.as_deref(), Some("node"));
        assert_eq!(found[0].pid, Some(123));
        assert_eq!(found[1].port, 5432);
        assert_eq!(found[1].pid, None);
    }

    #[test]
    fn both_address_families_are_one_server() {
        let text = "LISTEN 0 1 0.0.0.0:80 0.0.0.0:* users:((\"n\",pid=9,fd=1))\n\
                    LISTEN 0 1 [::]:80 [::]:* users:((\"n\",pid=9,fd=2))\n";
        assert_eq!(dedupe(parse_ss("U", text)).len(), 1);
    }

    #[test]
    fn stopping_uses_separate_arguments_and_spares_the_system() {
        let spec = stop_spec(&Origin::Wsl("Ubuntu".into()), 77).unwrap();
        assert_eq!(spec.args, ["-d", "Ubuntu", "-e", "kill", "77"]);
        assert!(stop_spec(&Origin::Windows, 4).is_err());
        assert!(stop_spec(&Origin::Wsl("-x".into()), 77).is_err());
    }
}
