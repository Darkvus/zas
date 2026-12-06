use std::path::PathBuf;

use super::ProcessSpec;

/// Something Windows does for the whole machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCommand {
    Lock,
    Sleep,
    SignOut,
    Restart,
    Shutdown,
    EmptyRecycleBin,
}

impl SystemCommand {
    /// Whether it loses something the user may not want to lose, so it asks first.
    pub fn needs_confirmation(self) -> bool {
        !matches!(self, Self::Lock | Self::Sleep)
    }

    /// The process that does it. Every program and argument is a constant.
    pub fn spec(self) -> ProcessSpec {
        let (program, args): (&str, &[&str]) = match self {
            Self::Lock => ("rundll32.exe", &["user32.dll,LockWorkStation"]),
            Self::Sleep => ("rundll32.exe", &["powrprof.dll,SetSuspendState", "0,1,0"]),
            Self::SignOut => ("shutdown.exe", &["/l"]),
            Self::Restart => ("shutdown.exe", &["/r", "/t", "0"]),
            Self::Shutdown => ("shutdown.exe", &["/s", "/t", "0"]),
            Self::EmptyRecycleBin => (
                "powershell.exe",
                &[
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Clear-RecycleBin -Force -ErrorAction SilentlyContinue",
                ],
            ),
        };
        ProcessSpec {
            program: program.into(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            cwd: PathBuf::from("."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lock_and_sleep_skip_the_confirmation() {
        use SystemCommand::*;
        for c in [SignOut, Restart, Shutdown, EmptyRecycleBin] {
            assert!(c.needs_confirmation(), "{c:?}");
        }
        assert!(!Lock.needs_confirmation() && !Sleep.needs_confirmation());
    }

    #[test]
    fn restarting_and_shutting_down_are_immediate_and_distinct() {
        assert_eq!(SystemCommand::Restart.spec().args, ["/r", "/t", "0"]);
        assert_eq!(SystemCommand::Shutdown.spec().args, ["/s", "/t", "0"]);
        assert_eq!(SystemCommand::SignOut.spec().program, "shutdown.exe");
    }
}
