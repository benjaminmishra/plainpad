//! Note storage: the single owner of where notes live and how they are read
//! and written.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DEFAULT_NOTE_RELATIVE_PATH: &str = "Library/Application Support/PlainPad/default-note.txt";

pub fn default_note_path() -> io::Result<PathBuf> {
    let home = env::var_os("HOME")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(DEFAULT_NOTE_RELATIVE_PATH))
}

pub fn load(path: &Path) -> io::Result<Vec<u8>> {
    fs::read(path)
}

pub fn save(path: &Path, text: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)
}

pub fn reset_default_note() -> io::Result<()> {
    save(&default_note_path()?, b"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

    /// A unique note path whose whole directory is removed on drop.
    struct TempNote(PathBuf);

    impl TempNote {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            Self(
                env::temp_dir()
                    .join(format!("plainpad-note-store-{}-{}", std::process::id(), id))
                    .join("nested")
                    .join("note.txt"),
            )
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempNote {
        fn drop(&mut self) {
            if let Some(root) = self.0.parent().and_then(Path::parent) {
                fs::remove_dir_all(root).ok();
            }
        }
    }

    #[test]
    fn save_creates_parent_directories_and_load_round_trips() {
        let note = TempNote::new();
        save(note.path(), b"hello note").expect("save");
        assert_eq!(load(note.path()).expect("load"), b"hello note");
    }

    #[test]
    fn save_truncates_existing_content() {
        let note = TempNote::new();
        save(note.path(), b"longer content").expect("first save");
        save(note.path(), b"short").expect("second save");
        assert_eq!(load(note.path()).expect("load"), b"short");
    }

    #[test]
    fn load_missing_file_is_an_error() {
        let note = TempNote::new();
        assert!(load(note.path()).is_err());
    }

    #[test]
    fn default_note_path_lives_under_home() {
        if env::var_os("HOME").is_none() {
            return;
        }
        let path = default_note_path().expect("default path");
        assert!(path.ends_with(DEFAULT_NOTE_RELATIVE_PATH));
    }
}
