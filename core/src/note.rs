//! Note storage: the single owner of where notes live and how they are read
//! and written.

use std::env;
use std::fs;
use std::io;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const DEFAULT_NOTE_RELATIVE_PATH: &str = "default-note.txt";

pub fn default_note_path() -> io::Result<PathBuf> {
    let dir = default_note_dir().ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "the user config directory is not set")
    })?;
    Ok(dir.join(DEFAULT_NOTE_RELATIVE_PATH))
}

/// PlainPad's configuration directory for this platform.
pub fn default_note_dir() -> Option<PathBuf> {
    config_base_dir().map(|base| base.join("PlainPad"))
}

#[cfg(target_os = "macos")]
fn config_base_dir() -> Option<PathBuf> {
    env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
}

#[cfg(target_os = "windows")]
fn config_base_dir() -> Option<PathBuf> {
    env::var_os("APPDATA").map(PathBuf::from)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn config_base_dir() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

/// Error from [`load_text`]: either file I/O or contents that are not UTF-8.
#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    NotUtf8,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Io(err) => write!(formatter, "Could not read note: {err}"),
            LoadError::NotUtf8 => write!(formatter, "The note is not valid UTF-8 text."),
        }
    }
}

/// Reads a UTF-8 note. Returns None when the file does not exist, so callers
/// never confuse "missing" with "unreadable".
pub fn load_text(path: &Path) -> Result<Option<String>, LoadError> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| LoadError::NotUtf8),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(LoadError::Io(err)),
    }
}

/// Writes through a sibling temporary file and an atomic rename, so a crash
/// or full disk mid-write cannot truncate the existing note.
pub fn save(path: &Path, text: &[u8]) -> io::Result<()> {
    let temp = temp_path(path);
    let result = match write_and_rename(&temp, path, text) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            write_and_rename(&temp, path, text)
        }
        other => other,
    };
    if result.is_err() {
        fs::remove_file(&temp).ok();
    }
    result
}

fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut temp = path.to_path_buf();
    temp.set_file_name(format!(".{name}.tmp-{}", std::process::id()));
    temp
}

fn write_and_rename(temp: &Path, path: &Path, text: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(temp)?;
    file.write_all(text)?;
    file.sync_data()?;
    drop(file);
    fs::rename(temp, path)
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
        assert_eq!(load_text(note.path()).expect("load"), Some("hello note".into()));
    }

    #[test]
    fn save_truncates_existing_content() {
        let note = TempNote::new();
        save(note.path(), b"longer content").expect("first save");
        save(note.path(), b"short").expect("second save");
        assert_eq!(load_text(note.path()).expect("load"), Some("short".into()));
    }

    #[test]
    fn load_missing_file_is_none() {
        let note = TempNote::new();
        assert_eq!(load_text(note.path()).expect("missing"), None);
    }

    #[test]
    fn load_rejects_non_utf8_content() {
        let note = TempNote::new();
        fs::create_dir_all(note.path().parent().unwrap()).unwrap();
        fs::write(note.path(), [0xff, 0xfe]).unwrap();
        assert!(matches!(load_text(note.path()), Err(LoadError::NotUtf8)));
    }

    #[test]
    fn save_leaves_no_temporary_file() {
        let note = TempNote::new();
        save(note.path(), b"content").expect("save");
        assert!(!temp_path(note.path()).exists());
    }

    #[test]
    fn default_note_path_is_in_the_plainpad_config_dir() {
        let Some(dir) = default_note_dir() else {
            return;
        };
        let path = default_note_path().expect("default path");
        assert_eq!(path, dir.join(DEFAULT_NOTE_RELATIVE_PATH));
    }
}
