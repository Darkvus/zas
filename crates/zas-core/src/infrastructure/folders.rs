//! Looks for git repositories in folders of the file system.

use std::fs;
use std::path::{Path, PathBuf};

/// How many folders below a root a repository may be: `root\a\b` is found,
/// `root\a\b\c` is not. The same reach as the scan inside WSL.
const DEPTH: usize = 2;
/// A safety net for roots that hold something huge, such as a whole drive.
const MAX_FOLDERS: usize = 5000;

/// Replaces `%NAME%` with the value of the environment variable. A variable that
/// does not exist leaves the text as it was, which then matches no folder.
pub fn expand_env(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) => match std::env::var(&after[..end]) {
                Ok(value) if !after[..end].is_empty() => {
                    out.push_str(&value);
                    rest = &after[end + 1..];
                }
                _ => {
                    out.push('%');
                    rest = after;
                }
            },
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The folders under `roots` that hold a `.git`, as paths. Links are not followed.
pub fn find_git_folders(roots: &[String]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut seen = 0;
    for root in roots {
        walk(Path::new(&expand_env(root)), 0, &mut seen, &mut found);
    }
    found.sort();
    found.dedup();
    found
}

fn walk(folder: &Path, depth: usize, seen: &mut usize, found: &mut Vec<PathBuf>) {
    if *seen >= MAX_FOLDERS {
        return;
    }
    *seen += 1;
    // `.git` may be a folder, or a file in a worktree or a submodule.
    if depth > 0 && folder.join(".git").exists() {
        found.push(folder.to_path_buf());
        return;
    }
    if depth >= DEPTH {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_folder = entry.file_type().is_ok_and(|t| t.is_dir());
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if is_folder && !hidden {
            walk(&entry.path(), depth + 1, seen, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str, folders: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("zas-folders-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for f in folders {
            fs::create_dir_all(root.join(f)).unwrap();
        }
        root
    }

    #[test]
    fn finds_repositories_up_to_two_levels_deep() {
        let root = tree("depth", &["a/.git", "b/c/.git", "d/e/f/.git", "plain/x"]);
        let found = find_git_folders(&[root.to_string_lossy().into_owned()]);
        let names: Vec<_> = found
            .iter()
            .map(|p| {
                p.strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        assert_eq!(names, ["a", "b/c"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_repository_is_not_searched_for_more_repositories() {
        let root = tree("nested", &["a/.git", "a/sub/.git"]);
        let found = find_git_folders(&[root.to_string_lossy().into_owned()]);
        assert_eq!(found.len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_missing_root_finds_nothing() {
        assert!(find_git_folders(&["/zas/no/such/folder".into()]).is_empty());
    }

    #[test]
    fn expands_variables_and_leaves_unknown_ones() {
        std::env::set_var("ZAS_TEST_HOME", "C:\\Users\\a");
        assert_eq!(expand_env("%ZAS_TEST_HOME%\\code"), "C:\\Users\\a\\code");
        assert_eq!(expand_env("%ZAS_NO_SUCH_VAR%\\x"), "%ZAS_NO_SUCH_VAR%\\x");
        assert_eq!(expand_env("100% sure"), "100% sure");
    }
}
