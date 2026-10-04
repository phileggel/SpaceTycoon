//! File primitives for JSON persistence: a whole-file replace that a crash or
//! a second writer cannot leave half-done, and a read with a size limit. Knows
//! nothing of what the files hold.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

/// Replace `path` with `bytes`, whole or not at all: the bytes are written
/// and flushed to a temporary file beside it, which is then renamed over it.
/// A failure at any point leaves the previous file as it was and removes the
/// temporary one. The folder is created on demand.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    let written = (|| {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        // Reach the disk before the rename, so a power loss cannot leave an
        // empty file under the final name.
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// What reading a file gave.
#[derive(Debug, PartialEq, Eq)]
pub enum FileText {
    /// There is no such file.
    Missing,
    /// The file's text.
    Text(String),
    /// The file is larger than the limit, is not text, or could not be read.
    Unreadable,
}

/// Read `path` as text, refusing anything over `limit` bytes so a huge or
/// endless file cannot exhaust memory.
pub fn read_text_capped(path: &Path, limit: u64) -> FileText {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return FileText::Missing,
        Err(_) => return FileText::Unreadable,
    };
    let mut text = String::new();
    match file.take(limit + 1).read_to_string(&mut text) {
        Ok(read) if read as u64 <= limit => FileText::Text(text),
        _ => FileText::Unreadable,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

    /// A folder of its own that does not exist yet.
    pub(crate) fn fresh_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spacetycoon-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .expect("the folder exists")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    // SAV-012: the folder is created on demand and the file reads back whole.
    #[test]
    fn test_write_atomic_creates_the_folder_and_the_file() {
        let path = fresh_dir().join("save.json");
        write_atomic(&path, b"first").expect("write");
        assert_eq!(read_text_capped(&path, 100), FileText::Text("first".into()));
    }

    // SAV-012: a second write replaces the first and leaves no temporary file.
    #[test]
    fn test_write_atomic_replaces_the_file_and_leaves_no_temporary_one() {
        let dir = fresh_dir();
        let path = dir.join("save.json");
        write_atomic(&path, b"first").expect("first write");
        write_atomic(&path, b"second").expect("second write");
        assert_eq!(
            read_text_capped(&path, 100),
            FileText::Text("second".into())
        );
        assert_eq!(names_in(&dir), vec!["save.json".to_string()]);
    }

    // SAV-012: a write that cannot start leaves the previous file whole.
    #[test]
    fn test_a_write_that_cannot_start_keeps_the_previous_file() {
        let dir = fresh_dir();
        let path = dir.join("save.json");
        write_atomic(&path, b"first").expect("first write");
        // A folder where the temporary file should go.
        fs::create_dir(dir.join("save.tmp")).expect("block the temporary file");

        assert!(write_atomic(&path, b"second").is_err());
        assert_eq!(read_text_capped(&path, 100), FileText::Text("first".into()));
    }

    // SAV-012: a write that fails at the rename removes its temporary file.
    #[test]
    fn test_a_write_that_cannot_finish_removes_its_temporary_file() {
        let dir = fresh_dir();
        let path = dir.join("save.json");
        // A non-empty folder under the final name: the rename cannot replace it.
        fs::create_dir_all(path.join("occupied")).expect("block the final name");

        assert!(write_atomic(&path, b"second").is_err());
        assert_eq!(names_in(&dir), vec!["save.json".to_string()]);
    }

    // A file over the limit is not read into memory.
    #[test]
    fn test_read_text_capped_refuses_a_file_over_the_limit() {
        let path = fresh_dir().join("save.json");
        write_atomic(&path, b"123456").expect("write");
        assert_eq!(read_text_capped(&path, 6), FileText::Text("123456".into()));
        assert_eq!(read_text_capped(&path, 5), FileText::Unreadable);
    }

    #[test]
    fn test_read_text_capped_tells_a_missing_file_from_an_unreadable_one() {
        let dir = fresh_dir();
        assert_eq!(
            read_text_capped(&dir.join("save.json"), 100),
            FileText::Missing
        );
        let path = dir.join("save.json");
        write_atomic(&path, &[0xff, 0xfe]).expect("write");
        assert_eq!(read_text_capped(&path, 100), FileText::Unreadable);
    }
}
