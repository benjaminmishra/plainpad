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

    fn temp_file() -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        env::temp_dir()
            .join(format!("plainpad-note-store-{}-{}", std::process::id(), id))
            .join("nested")
            .join("note.txt")
    }

    #[test]
    fn save_creates_parent_directories_and_load_round_trips() {
        let path = temp_file();
        save(&path, b"hello note").expect("save");
        assert_eq!(load(&path).expect("load"), b"hello note");
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).ok();
    }

    #[test]
    fn save_truncates_existing_content() {
        let path = temp_file();
        save(&path, b"longer content").expect("first save");
        save(&path, b"short").expect("second save");
        assert_eq!(load(&path).expect("load"), b"short");
        fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).ok();
    }

    #[test]
    fn load_missing_file_is_an_error() {
        let path = temp_file();
        assert!(load(&path).is_err());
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
