//! Reads files for the preview.

use std::fs::{self, File};
use std::io::Read;
use std::time::UNIX_EPOCH;

use crate::application::{FileInfo, FileReader};

#[derive(Debug, Default, Clone, Copy)]
pub struct StdFiles;

impl FileReader for StdFiles {
    fn info(&self, path: &str) -> Option<FileInfo> {
        let meta = fs::metadata(path).ok()?;
        Some(FileInfo {
            size: meta.len(),
            modified: meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|age| age.as_secs()),
            is_dir: meta.is_dir(),
        })
    }

    fn read_head(&self, path: &str, max: usize) -> Option<Vec<u8>> {
        // Only regular files: opening a device or a pipe could wait for ever.
        if !fs::metadata(path).ok()?.is_file() {
            return None;
        }
        let mut head = Vec::new();
        File::open(path)
            .ok()?
            .take(max as u64)
            .read_to_end(&mut head)
            .ok()?;
        Some(head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("zas-files-{}-{name}", std::process::id()))
    }

    #[test]
    fn reads_only_the_start_of_a_file() {
        let path = temp("head.txt");
        File::create(&path)
            .unwrap()
            .write_all(b"0123456789")
            .unwrap();
        let path_text = path.to_str().unwrap();
        assert_eq!(StdFiles.read_head(path_text, 4), Some(b"0123".to_vec()));
        let info = StdFiles.info(path_text).unwrap();
        assert_eq!((info.size, info.is_dir), (10, false));
        assert!(info.modified.is_some());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_folder_has_info_but_no_head_and_a_missing_path_has_neither() {
        let dir = std::env::temp_dir();
        let dir_text = dir.to_str().unwrap();
        assert!(StdFiles.info(dir_text).unwrap().is_dir);
        assert_eq!(StdFiles.read_head(dir_text, 4), None);
        assert_eq!(StdFiles.info("/no/such/zas/file"), None);
    }
}
