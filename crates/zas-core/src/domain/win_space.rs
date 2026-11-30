//! `Win+Space` belongs to Windows, so it cannot be registered as a hotkey and has
//! to be taken from the keyboard stream. These are the rules for doing so.

/// Whether a shortcut written by the user means `Win+Space`.
pub fn is_win_space(shortcut: &str) -> bool {
    let compact: String = shortcut
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    matches!(
        compact.as_str(),
        "win+space" | "windows+space" | "super+space"
    )
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// What to do with a space key event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Let the system and the other programs receive it.
    Pass,
    /// The shortcut was pressed: open the launcher and keep the event.
    Trigger,
    /// Part of a shortcut already handled: keep the event.
    Swallow,
}

#[derive(Debug, Default)]
pub struct WinSpace {
    /// Between a trigger and the release of the space key.
    holding: bool,
}

impl WinSpace {
    pub fn on_space(&mut self, pressed: bool, modifiers: Modifiers) -> Verdict {
        let wanted = modifiers.win && !modifiers.ctrl && !modifiers.alt && !modifiers.shift;
        match (pressed, self.holding) {
            (true, false) if wanted => {
                self.holding = true;
                Verdict::Trigger
            }
            (true, true) if wanted => Verdict::Swallow,
            // A new press without the shortcut means a release went unseen.
            (true, _) => {
                self.holding = false;
                Verdict::Pass
            }
            (false, true) => {
                self.holding = false;
                Verdict::Swallow
            }
            (false, false) => Verdict::Pass,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIN: Modifiers = Modifiers {
        win: true,
        ctrl: false,
        alt: false,
        shift: false,
    };
    const NONE: Modifiers = Modifiers { win: false, ..WIN };

    #[test]
    fn recognises_the_ways_of_writing_it() {
        for text in ["Win+Space", "win + space", "SUPER+SPACE", "Windows+Space"] {
            assert!(is_win_space(text), "{text}");
        }
        for text in ["Alt+Space", "Win+Shift+Space", "Win+S", "Space", ""] {
            assert!(!is_win_space(text), "{text}");
        }
    }

    #[test]
    fn triggers_once_and_keeps_the_whole_key_press() {
        let mut keys = WinSpace::default();
        assert_eq!(keys.on_space(true, WIN), Verdict::Trigger);
        // Auto-repeat while held.
        assert_eq!(keys.on_space(true, WIN), Verdict::Swallow);
        assert_eq!(keys.on_space(false, WIN), Verdict::Swallow);
        assert_eq!(keys.on_space(true, WIN), Verdict::Trigger);
    }

    #[test]
    fn keeps_the_release_even_if_win_was_released_first() {
        let mut keys = WinSpace::default();
        keys.on_space(true, WIN);
        assert_eq!(keys.on_space(false, NONE), Verdict::Swallow);
    }

    #[test]
    fn leaves_plain_typing_alone() {
        let mut keys = WinSpace::default();
        assert_eq!(keys.on_space(true, NONE), Verdict::Pass);
        assert_eq!(keys.on_space(false, NONE), Verdict::Pass);
    }

    #[test]
    fn leaves_other_combinations_to_their_owners() {
        for other in [
            Modifiers { ctrl: true, ..WIN },
            Modifiers { alt: true, ..WIN },
            Modifiers { shift: true, ..WIN },
        ] {
            assert_eq!(
                WinSpace::default().on_space(true, other),
                Verdict::Pass,
                "{other:?}"
            );
        }
    }

    #[test]
    fn recovers_when_the_release_was_never_seen() {
        // For example, the session was locked while the keys were down.
        let mut keys = WinSpace::default();
        keys.on_space(true, WIN);
        assert_eq!(keys.on_space(true, NONE), Verdict::Pass);
        assert_eq!(keys.on_space(false, NONE), Verdict::Pass);
    }
}
