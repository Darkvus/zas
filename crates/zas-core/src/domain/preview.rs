//! What the preview pane shows for a project, a file or a clipboard entry, and how
//! the raw output of git and the file system becomes that.

/// How many commits of a project the preview lists.
pub const PREVIEW_COMMITS: usize = 5;
/// How many lines of a text file the preview shows.
pub const PREVIEW_FILE_LINES: usize = 40;
/// How many lines of a README the preview shows.
pub const PREVIEW_README_LINES: usize = 12;
/// How much of a file is read: enough for the lines above, never the whole file.
pub const FILE_HEAD_BYTES: usize = 16 * 1024;
/// How much of a README is read.
pub const README_HEAD_BYTES: usize = 4 * 1024;
/// A longer line is cut, so a minified file cannot fill the pane.
const MAX_LINE_CHARS: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileContent {
    Text {
        text: String,
        truncated: bool,
    },
    /// Not text: nothing is shown.
    Binary,
    Folder,
    /// The file cannot be read, such as one that was deleted.
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    Project {
        place: String,
        path: String,
        branch: Option<String>,
        dirty: bool,
        commits: Vec<String>,
        readme: Option<String>,
    },
    File {
        path: String,
        size: Option<u64>,
        /// Seconds since 1970; the UI formats it in the user's language.
        modified: Option<u64>,
        content: FileContent,
    },
    Clip {
        text: String,
        chars: usize,
    },
}

/// `1536` as `1.5 KB`. Units of 1024, the way Windows Explorer counts.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Reads the first line of `git status --porcelain=v1 -b --untracked-files=no`:
/// the branch, and whether any tracked file has changes.
pub fn parse_status(text: &str) -> (Option<String>, bool) {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().and_then(|l| l.strip_prefix("## "));
    let dirty = lines.next().is_some();
    let branch = header.and_then(|h| {
        let h = h.trim();
        if h.starts_with("HEAD (no branch)") {
            return None;
        }
        let h = h.strip_prefix("No commits yet on ").unwrap_or(h);
        let h = h.strip_prefix("Initial commit on ").unwrap_or(h);
        let name = h.split("...").next().unwrap_or(h);
        let name = name.split(" [").next().unwrap_or(name).trim();
        (!name.is_empty()).then(|| name.to_owned())
    });
    (branch, dirty)
}

/// The lines of `git log --oneline`, at most [`PREVIEW_COMMITS`].
pub fn parse_commits(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| cut_line(l.trim()))
        .filter(|l| !l.is_empty())
        .take(PREVIEW_COMMITS)
        .collect()
}

fn cut_line(line: &str) -> String {
    if line.chars().count() > MAX_LINE_CHARS {
        let cut: String = line.chars().take(MAX_LINE_CHARS).collect();
        format!("{cut}…")
    } else {
        line.to_owned()
    }
}

/// The first `max` lines, and whether there were more.
fn head_lines(text: &str, max: usize) -> (String, bool) {
    let mut lines = text.lines();
    let kept: Vec<String> = lines.by_ref().take(max).map(cut_line).collect();
    (kept.join("\n"), lines.next().is_some())
}

/// The top of a README, without the blank lines before it. None if it says nothing.
pub fn readme_head(text: &str) -> Option<String> {
    let trimmed = text.trim_start_matches(['\u{feff}', '\n', '\r', ' ', '\t']);
    let (head, more) = head_lines(trimmed, PREVIEW_README_LINES);
    let head = head.trim_end().to_owned();
    if head.is_empty() {
        None
    } else if more {
        Some(format!("{head}\n…"))
    } else {
        Some(head)
    }
}

/// What the first bytes of a file show. `size` is the whole file, to know whether
/// `head` is all of it. A NUL byte means it is not text.
pub fn file_content(head: &[u8], size: u64) -> FileContent {
    if head.contains(&0) {
        return FileContent::Binary;
    }
    // A cut may fall in the middle of a character: that is not a reason to refuse.
    let text = match std::str::from_utf8(head) {
        Ok(text) => text.to_owned(),
        Err(error) if error.error_len().is_none() => {
            String::from_utf8_lossy(&head[..error.valid_up_to()]).into_owned()
        }
        Err(_) => String::from_utf8_lossy(head).into_owned(),
    };
    let (text, more_lines) = head_lines(&text, PREVIEW_FILE_LINES);
    FileContent::Text {
        text,
        truncated: more_lines || size > head.len() as u64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_the_unit_that_keeps_them_short() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(5 * 1024 * 1024), "5.0 MB");
        assert_eq!(format_size(300 * 1024), "300 KB");
        assert_eq!(format_size(u64::MAX), "16777216 TB");
    }

    #[test]
    fn the_status_header_gives_the_branch_and_changes_make_it_dirty() {
        assert_eq!(
            parse_status("## main...origin/main [ahead 1]\n"),
            (Some("main".into()), false)
        );
        assert_eq!(
            parse_status("## feat/x\n M src/a.rs\n"),
            (Some("feat/x".into()), true)
        );
        assert_eq!(parse_status("## HEAD (no branch)\n"), (None, false));
        assert_eq!(
            parse_status("## No commits yet on main\n"),
            (Some("main".into()), false)
        );
        assert_eq!(parse_status(""), (None, false));
        assert_eq!(parse_status("fatal: not a git repository"), (None, false));
    }

    #[test]
    fn at_most_five_commits_without_blank_lines() {
        let log = "a1 one\n\nb2 two\nc3 three\nd4 four\ne5 five\nf6 six\n";
        let commits = parse_commits(log);
        assert_eq!(commits.len(), PREVIEW_COMMITS);
        assert_eq!(commits[0], "a1 one");
        assert_eq!(commits[4], "e5 five");
        assert!(parse_commits("").is_empty());
    }

    #[test]
    fn a_long_commit_subject_is_cut() {
        let subject = format!("abc {}", "x".repeat(1000));
        let commits = parse_commits(&subject);
        assert_eq!(commits[0].chars().count(), MAX_LINE_CHARS + 1);
        assert!(commits[0].ends_with('…'));
    }

    #[test]
    fn a_readme_starts_at_its_first_line_and_says_when_there_is_more() {
        assert_eq!(
            readme_head("\n\n# Zas\nhello\n").as_deref(),
            Some("# Zas\nhello")
        );
        assert_eq!(readme_head("  \n \n"), None);
        let long: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let head = readme_head(&long).unwrap();
        assert_eq!(head.lines().count(), PREVIEW_README_LINES + 1);
        assert!(head.ends_with('…'));
    }

    #[test]
    fn a_file_with_a_nul_byte_has_no_content() {
        assert_eq!(file_content(b"MZ\0\0\x03", 5), FileContent::Binary);
    }

    #[test]
    fn a_text_file_shows_its_first_forty_lines() {
        let all: String = (1..=100).map(|n| format!("{n}\n")).collect();
        let FileContent::Text { text, truncated } = file_content(all.as_bytes(), all.len() as u64)
        else {
            panic!("text expected");
        };
        assert_eq!(text.lines().count(), PREVIEW_FILE_LINES);
        assert!(truncated);
        let FileContent::Text { text, truncated } = file_content(b"a\nb\n", 4) else {
            panic!("text expected");
        };
        assert_eq!(text, "a\nb");
        assert!(!truncated);
    }

    #[test]
    fn a_cut_in_the_middle_of_a_character_is_not_binary() {
        let bytes = "añ".as_bytes();
        let cut = &bytes[..2];
        assert_eq!(
            file_content(cut, bytes.len() as u64 + 10),
            FileContent::Text {
                text: "a".into(),
                truncated: true
            }
        );
    }

    #[test]
    fn a_file_larger_than_what_was_read_is_truncated() {
        let FileContent::Text { truncated, .. } = file_content(b"abc", 5000) else {
            panic!("text expected");
        };
        assert!(truncated);
    }
}
