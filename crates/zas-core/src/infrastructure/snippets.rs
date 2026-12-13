//! `snippets.toml`: the user's snippets, read again every time the launcher opens.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;

use crate::domain::Snippet;

/// Written when there is no file yet, so that the user has something to start from.
/// Everything in it is a comment: it adds no snippet.
pub const EXAMPLE: &str = r##"# Snippets: pieces of text you type often.
#
# Type `snip` in Zas to list them, or just the keyword of one. `Enter` copies the
# text; `Ctrl+Enter` pastes it into the window you were using.
#
# In `text` you can use:
#   {date}       today, as 2026-03-07
#   {time}       the time, as 09:05
#   {clipboard}  what is on the clipboard
#
# [[snippets]]
# keyword = "sig"
# name = "Email signature"
# text = """
# Kind regards,
# Your Name
# """
#
# [[snippets]]
# keyword = "today"
# name = "Today's date"
# text = "{date}"
#
# [[snippets]]
# keyword = "quote"
# name = "Quote the clipboard"
# text = "> {clipboard}"
"##;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SnippetSet {
    pub snippets: Vec<Snippet>,
    /// What is wrong with the file, to tell the user. The valid snippets still work.
    pub problems: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    snippets: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    keyword: String,
    #[serde(default)]
    name: String,
    text: String,
}

/// Reads the text of a snippets file. A keyword that is used twice keeps the first.
pub fn parse_snippets(text: &str) -> SnippetSet {
    let file: File = match toml::from_str(text) {
        Ok(file) => file,
        Err(error) => {
            return SnippetSet {
                snippets: Vec::new(),
                problems: vec![error.message().to_owned()],
            }
        }
    };
    let mut set = SnippetSet::default();
    for entry in file.snippets {
        let keyword = entry.keyword.trim().to_owned();
        let name = if entry.name.trim().is_empty() {
            keyword.clone()
        } else {
            entry.name.trim().to_owned()
        };
        let snippet = Snippet {
            keyword,
            name,
            text: entry.text,
        };
        if !snippet.is_valid() {
            set.problems.push(format!(
                "the snippet {:?} needs a keyword of one word and a text",
                snippet.keyword
            ));
        } else if set
            .snippets
            .iter()
            .any(|s| s.keyword.eq_ignore_ascii_case(&snippet.keyword))
        {
            set.problems
                .push(format!("the keyword {:?} is used twice", snippet.keyword));
        } else {
            set.snippets.push(snippet);
        }
    }
    set
}

/// Reads the file. One that does not exist has no snippets and no problem.
pub fn load_snippets(path: &Path) -> SnippetSet {
    match fs::read_to_string(path) {
        Ok(text) => parse_snippets(&text),
        Err(error) if error.kind() == ErrorKind::NotFound => SnippetSet::default(),
        Err(error) => SnippetSet {
            snippets: Vec::new(),
            problems: vec![format!("cannot read the file: {error}")],
        },
    }
}

/// Creates the file with the example, unless it is already there.
pub fn ensure_snippets_file(path: &Path) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => std::io::Write::write_all(&mut file, EXAMPLE.as_bytes()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_snippets_in_order() {
        let set = parse_snippets(
            r#"
[[snippets]]
keyword = "sig"
name = "Signature"
text = "Regards"

[[snippets]]
keyword = "d"
text = "{date}"
"#,
        );
        assert!(set.problems.is_empty(), "{:?}", set.problems);
        assert_eq!(set.snippets.len(), 2);
        assert_eq!(set.snippets[0].name, "Signature");
        // Without a name the keyword stands in.
        assert_eq!(set.snippets[1].name, "d");
    }

    #[test]
    fn a_bad_snippet_is_reported_and_the_others_still_work() {
        let set = parse_snippets(
            r#"
[[snippets]]
keyword = "a b"
text = "x"
[[snippets]]
keyword = "ok"
text = "x"
[[snippets]]
keyword = "OK"
text = "y"
[[snippets]]
keyword = "empty"
text = ""
"#,
        );
        assert_eq!(set.snippets.len(), 1);
        assert_eq!(set.snippets[0].keyword, "ok");
        assert_eq!(set.problems.len(), 3);
    }

    #[test]
    fn a_file_that_is_not_toml_is_a_problem_not_a_crash() {
        let set = parse_snippets("[[snippets]\nkeyword = ");
        assert!(set.snippets.is_empty());
        assert_eq!(set.problems.len(), 1);
        // An unknown field is a typo worth telling about.
        assert_eq!(
            parse_snippets("[[snippets]]\nkeyword='a'\ntext='b'\ntitle='c'")
                .problems
                .len(),
            1
        );
    }

    #[test]
    fn the_example_adds_no_snippet_and_is_valid_when_uncommented() {
        assert_eq!(parse_snippets(EXAMPLE), SnippetSet::default());
        let uncommented: String = EXAMPLE
            .lines()
            .skip_while(|line| *line != "# [[snippets]]")
            .map(|line| line.strip_prefix("# ").unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n");
        let set = parse_snippets(&uncommented);
        assert!(set.problems.is_empty(), "{:?}\n{uncommented}", set.problems);
        assert_eq!(set.snippets.len(), 3);
    }

    #[test]
    fn the_example_file_of_the_repository_is_valid() {
        let set = parse_snippets(include_str!("../../../../examples/snippets.toml"));
        assert!(set.problems.is_empty(), "{:?}", set.problems);
        assert_eq!(set.snippets.len(), 4);
    }

    #[test]
    fn the_file_is_created_once_and_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("zas-snippets-{}", std::process::id()));
        let path = dir.join("snippets.toml");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(load_snippets(&path), SnippetSet::default());
        ensure_snippets_file(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), EXAMPLE);
        fs::write(&path, "# mine").unwrap();
        ensure_snippets_file(&path).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "# mine");
        fs::remove_dir_all(&dir).unwrap();
    }
}
