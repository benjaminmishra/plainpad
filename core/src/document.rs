//! The document model shared by every UI shell: open tabs, selection,
//! autosave and error reporting.

use crate::note;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub const MAX_TABS: usize = 10;
pub const AUTOSAVE_DELAY_MS: u64 = 400;

#[derive(Debug)]
pub struct Tab {
    pub id: u64,
    pub text: String,
    pub url: Option<PathBuf>,
    dirty: bool,
    autosave_pending: bool,
}

impl Tab {
    fn new(id: u64, text: String, url: Option<PathBuf>) -> Self {
        Self {
            id,
            text,
            url,
            dirty: false,
            autosave_pending: false,
        }
    }

    pub fn display_name(&self) -> Cow<'_, str> {
        self.url
            .as_ref()
            .and_then(|url| url.file_name())
            .map(|name| name.to_string_lossy())
            .unwrap_or(Cow::Borrowed("Untitled"))
    }

    /// Name for the tab strip and window title, marked when unsaved.
    pub fn label(&self) -> Cow<'_, str> {
        let name = self.display_name();
        if self.dirty {
            Cow::Owned(format!("{name} *"))
        } else {
            name
        }
    }

    /// True when closing would lose text: never-saved non-empty buffers,
    /// buffers awaiting debounced autosave, and buffers whose last save failed.
    pub fn has_unsaved_changes(&self) -> bool {
        self.dirty
    }

    fn mark_saved(&mut self) {
        self.dirty = false;
        self.autosave_pending = false;
    }
}

pub struct Workspace {
    tabs: Vec<Tab>,
    selected: usize,
    next_id: u64,
    error: Option<String>,
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    pub fn new() -> Self {
        Self::with_default_note(note::default_note_path().ok())
    }

    /// `default` is where the autosaved note lives, or None when HOME is unset.
    pub fn with_default_note(default: Option<PathBuf>) -> Self {
        let mut workspace = Self {
            tabs: Vec::new(),
            selected: 0,
            next_id: 1,
            error: None,
        };
        workspace.open_default_note(default);
        workspace
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    /// The workspace always has at least one tab.
    pub fn selected(&self) -> &Tab {
        &self.tabs[self.selected]
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    pub fn can_add_tab(&self) -> bool {
        self.tabs.len() < MAX_TABS
    }

    pub fn has_pending_autosave(&self) -> bool {
        self.tabs.iter().any(|tab| tab.autosave_pending)
    }

    pub fn new_tab(&mut self) -> bool {
        if !self.can_add_tab() {
            self.error = Some(limit_message());
            return false;
        }
        self.flush_tab(self.selected);
        let tab = Tab::new(self.take_id(), String::new(), None);
        self.append(tab);
        true
    }

    /// Opens a file in a new tab, or selects its tab when already open.
    pub fn open(&mut self, path: &Path) -> bool {
        if let Some(index) = self.tabs.iter().position(|tab| tab.url.as_deref() == Some(path)) {
            self.select(index);
            return true;
        }
        if !self.can_add_tab() {
            self.error = Some(limit_message());
            return false;
        }
        match note::load_text(path) {
            Ok(Some(text)) => {
                self.flush_tab(self.selected);
                let tab = Tab::new(self.take_id(), text, Some(path.to_path_buf()));
                self.append(tab);
                true
            }
            Ok(None) => {
                self.error = Some(format!("Could not read {}.", path.display()));
                false
            }
            Err(err) => {
                self.error = Some(err.to_string());
                false
            }
        }
    }

    pub fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            let id = self.take_id();
            self.replace_tabs(Tab::new(id, String::new(), None));
        } else if index < self.selected {
            self.selected -= 1;
        } else if self.selected >= self.tabs.len() {
            self.selected = self.tabs.len() - 1;
        }
    }

    pub fn select(&mut self, index: usize) {
        if index < self.tabs.len() && index != self.selected {
            self.flush_tab(self.selected);
            self.selected = index;
        }
    }

    /// Selects the tab shown as `number`, counting from 1 like the menus.
    pub fn select_number(&mut self, number: usize) {
        if number >= 1 && number <= self.tabs.len() {
            self.select(number - 1);
        }
    }

    pub fn select_next(&mut self) {
        if self.tabs.len() > 1 {
            let next = (self.selected + 1) % self.tabs.len();
            self.select(next);
        }
    }

    pub fn select_previous(&mut self) {
        if self.tabs.len() > 1 {
            let previous = (self.selected + self.tabs.len() - 1) % self.tabs.len();
            self.select(previous);
        }
    }

    /// Replaces the selected buffer's text in memory and marks file-backed
    /// tabs for debounced autosave. Returns true when visible chrome state
    /// (dirty flag or pending autosave state) changed.
    pub fn edit_selected(&mut self, text: &str) -> bool {
        let tab = &mut self.tabs[self.selected];
        if tab.text == text {
            return false;
        }
        let was_dirty = tab.dirty;
        let was_pending = tab.autosave_pending;

        tab.text.clear();
        tab.text.push_str(text);
        if tab.url.is_some() {
            tab.dirty = true;
            tab.autosave_pending = true;
        } else {
            tab.dirty = !tab.text.is_empty();
            tab.autosave_pending = false;
        }

        tab.dirty != was_dirty || tab.autosave_pending != was_pending
    }

    /// Persists any pending debounced autosaves. Returns true when chrome state
    /// changed. Autosave failures leave the tab marked dirty without surfacing
    /// a modal error while typing; explicit saves surface the error.
    pub fn flush_autosave(&mut self) -> bool {
        let mut changed = false;
        for index in 0..self.tabs.len() {
            if self.flush_tab(index) {
                changed = true;
            }
        }
        changed
    }

    /// Saves the selected tab to its file. Untitled tabs are left alone.
    pub fn save_selected(&mut self) -> bool {
        let tab = &mut self.tabs[self.selected];
        let Some(path) = tab.url.as_deref() else {
            return false;
        };
        match note::save(path, tab.text.as_bytes()) {
            Ok(()) => {
                tab.mark_saved();
                self.error = None;
                true
            }
            Err(err) => {
                let message = format!("Could not save {}: {}", path.display(), err);
                tab.autosave_pending = false;
                self.error = Some(message);
                false
            }
        }
    }

    pub fn save_selected_as(&mut self, path: &Path) -> bool {
        let already_open = self
            .tabs
            .iter()
            .enumerate()
            .any(|(index, tab)| index != self.selected && tab.url.as_deref() == Some(path));
        if already_open {
            self.error = Some(format!(
                "{} is already open in another tab.",
                path.display()
            ));
            return false;
        }
        self.save_selected_to(path)
    }

    fn flush_tab(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs.get_mut(index) else {
            return false;
        };
        if !tab.autosave_pending {
            return false;
        }
        tab.autosave_pending = false;
        if let Some(path) = tab.url.as_deref() {
            if note::save(path, tab.text.as_bytes()).is_ok() {
                tab.dirty = false;
            }
        }
        true
    }

    fn save_selected_to(&mut self, path: &Path) -> bool {
        let result = note::save(path, self.tabs[self.selected].text.as_bytes());
        match result {
            Ok(()) => {
                let tab = &mut self.tabs[self.selected];
                tab.url = Some(path.to_path_buf());
                tab.mark_saved();
                self.error = None;
                true
            }
            Err(err) => {
                self.tabs[self.selected].autosave_pending = false;
                self.error = Some(format!("Could not save {}: {}", path.display(), err));
                false
            }
        }
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn append(&mut self, tab: Tab) {
        self.tabs.push(tab);
        self.selected = self.tabs.len() - 1;
    }

    fn replace_tabs(&mut self, tab: Tab) {
        self.tabs = vec![tab];
        self.selected = 0;
    }

    fn open_default_note(&mut self, default: Option<PathBuf>) {
        let Some(path) = default else {
            let id = self.take_id();
            self.replace_tabs(Tab::new(id, String::new(), None));
            return;
        };
        match note::load_text(&path) {
            Ok(Some(text)) => {
                let tab = Tab::new(self.take_id(), text, Some(path));
                self.replace_tabs(tab);
            }
            Ok(None) => {
                let tab = Tab::new(self.take_id(), String::new(), Some(path));
                self.replace_tabs(tab);
            }
            Err(err) => {
                // Never autosave over a file we could not read; detach the URL.
                self.error = Some(err.to_string());
                let id = self.take_id();
                self.replace_tabs(Tab::new(id, String::new(), None));
            }
        }
    }
}

fn limit_message() -> String {
    format!("You can have at most {MAX_TABS} tabs open. Close one first.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

    /// A unique note path whose whole directory is removed on drop.
    struct TempNote(PathBuf);

    impl TempNote {
        fn new() -> Self {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            Self(
                env::temp_dir()
                    .join(format!("plainpad-workspace-{}-{}", std::process::id(), id))
                    .join("note.txt"),
            )
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn write(&self, text: &str) {
            fs::create_dir_all(self.0.parent().unwrap()).expect("mkdir");
            fs::write(&self.0, text).expect("write");
        }
    }

    impl Drop for TempNote {
        fn drop(&mut self) {
            if let Some(root) = self.0.parent() {
                fs::remove_dir_all(root).ok();
            }
        }
    }

    fn workspace_with(note: &TempNote, text: &str) -> Workspace {
        note.write(text);
        Workspace::with_default_note(Some(note.path().to_path_buf()))
    }

    #[test]
    fn starts_with_the_default_note() {
        let note = TempNote::new();
        let workspace = workspace_with(&note, "saved note");
        assert_eq!(workspace.tabs().len(), 1);
        assert_eq!(workspace.selected().text, "saved note");
        assert_eq!(workspace.selected().url.as_deref(), Some(note.path()));
        assert_eq!(workspace.selected().display_name(), "note.txt");
    }

    #[test]
    fn label_marks_unsaved_tabs() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "saved");
        assert_eq!(workspace.selected().label(), "note.txt");
        assert!(workspace.new_tab());
        workspace.edit_selected("draft");
        assert_eq!(workspace.selected().label(), "Untitled *");
    }

    #[test]
    fn missing_default_note_starts_empty_without_writing() {
        let note = TempNote::new();
        let workspace = Workspace::with_default_note(Some(note.path().to_path_buf()));
        assert_eq!(workspace.selected().text, "");
        assert!(!note.path().exists());
    }

    #[test]
    fn unreadable_default_note_is_not_overwritten() {
        let note = TempNote::new();
        fs::create_dir_all(note.path().parent().unwrap()).unwrap();
        fs::write(note.path(), [0xff, 0xfe]).unwrap();
        let workspace = Workspace::with_default_note(Some(note.path().to_path_buf()));
        assert_eq!(workspace.selected().text, "");
        assert!(workspace.selected().url.is_none());
        assert!(workspace.error().is_some());
        assert_eq!(fs::read(note.path()).unwrap(), vec![0xff, 0xfe]);
    }

    #[test]
    fn new_tab_creates_an_empty_buffer_and_selects_it() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "saved");
        assert!(workspace.new_tab());
        assert_eq!(workspace.tabs().len(), 2);
        assert_eq!(workspace.selected_index(), 1);
        assert_eq!(workspace.selected().text, "");
        assert!(workspace.selected().url.is_none());
    }

    #[test]
    fn at_most_ten_tabs() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        for _ in 1..MAX_TABS {
            assert!(workspace.new_tab());
        }
        assert_eq!(workspace.tabs().len(), MAX_TABS);
        assert!(!workspace.new_tab());
        assert_eq!(workspace.tabs().len(), MAX_TABS);
        assert!(workspace.error().is_some());
    }

    #[test]
    fn open_adds_a_tab_with_the_file_content() {
        let note = TempNote::new();
        let other = TempNote::new();
        other.write("hello txt");
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.open(other.path()));
        assert_eq!(workspace.tabs().len(), 2);
        assert_eq!(workspace.selected().text, "hello txt");
        assert_eq!(workspace.selected().url.as_deref(), Some(other.path()));
    }

    #[test]
    fn opening_the_same_file_selects_the_existing_tab() {
        let note = TempNote::new();
        let other = TempNote::new();
        other.write("hello");
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.open(other.path()));
        assert!(workspace.new_tab());
        assert!(workspace.open(other.path()));
        assert_eq!(workspace.tabs().len(), 3);
        assert_eq!(workspace.selected_index(), 1);
    }

    #[test]
    fn opening_beyond_the_limit_fails() {
        let note = TempNote::new();
        let other = TempNote::new();
        other.write("extra");
        let mut workspace = workspace_with(&note, "");
        for _ in 1..MAX_TABS {
            assert!(workspace.new_tab());
        }
        assert!(!workspace.open(other.path()));
        assert!(workspace.error().is_some());
    }

    #[test]
    fn open_failure_surfaces_error() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(!workspace.open(Path::new("/nonexistent/plainpad/missing.txt")));
        assert!(workspace.error().is_some());
    }

    #[test]
    fn tabs_keep_independent_buffers() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "first");
        assert!(workspace.new_tab());
        workspace.edit_selected("second buffer");
        workspace.select(0);
        assert_eq!(workspace.selected().text, "first");
        workspace.select(1);
        assert_eq!(workspace.selected().text, "second buffer");
    }

    #[test]
    fn closing_selects_a_neighbor() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        assert!(workspace.new_tab());
        assert_eq!(workspace.selected_index(), 2);
        workspace.close(2);
        assert_eq!(workspace.selected_index(), 1);
        workspace.close(1);
        assert_eq!(workspace.selected_index(), 0);
    }

    #[test]
    fn closing_the_last_tab_opens_a_fresh_buffer() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "content");
        workspace.close(0);
        assert_eq!(workspace.tabs().len(), 1);
        assert_eq!(workspace.selected().text, "");
        assert!(workspace.selected().url.is_none());
    }

    #[test]
    fn select_by_number_counts_from_one() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        workspace.select_number(1);
        assert_eq!(workspace.selected_index(), 0);
        workspace.select_number(99);
        assert_eq!(workspace.selected_index(), 0);
    }

    #[test]
    fn select_next_and_previous_wrap() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        workspace.select_next();
        assert_eq!(workspace.selected_index(), 0);
        workspace.select_previous();
        assert_eq!(workspace.selected_index(), 1);
    }

    #[test]
    fn closing_an_earlier_tab_keeps_the_active_tab_selected() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "first");
        assert!(workspace.new_tab());
        workspace.edit_selected("second");
        assert!(workspace.new_tab());
        workspace.edit_selected("third");
        assert!(workspace.new_tab());
        workspace.edit_selected("fourth");

        workspace.select(2);
        assert_eq!(workspace.selected().text, "third");
        workspace.close(0);
        assert_eq!(workspace.selected_index(), 1);
        assert_eq!(workspace.selected().text, "third");
    }

    #[test]
    fn editing_defers_disk_write_until_flush_autosave() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "old");
        assert!(workspace.edit_selected("typed"));
        // Subsequent edits while already dirty do not change chrome state.
        assert!(!workspace.edit_selected("typed more"));
        // Unchanged text is a no-op.
        assert!(!workspace.edit_selected("typed more"));
        assert!(workspace.selected().has_unsaved_changes());
        assert!(workspace.has_pending_autosave());
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "old");

        assert!(workspace.flush_autosave());
        assert!(!workspace.flush_autosave());
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "typed more");
        assert!(!workspace.selected().has_unsaved_changes());
        assert!(!workspace.has_pending_autosave());
    }

    #[test]
    fn switching_tabs_flushes_pending_autosave() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "old");
        workspace.edit_selected("updated");
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "old");

        assert!(workspace.new_tab());
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "updated");
        assert!(!workspace.tabs()[0].has_unsaved_changes());
    }

    #[test]
    fn editing_an_untitled_tab_keeps_it_dirty_until_emptied() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        assert!(workspace.edit_selected("draft"));
        assert!(workspace.selected().has_unsaved_changes());
        assert!(!workspace.has_pending_autosave());
        assert!(!workspace.edit_selected("drafts"));
        assert!(workspace.edit_selected(""));
        assert!(!workspace.selected().has_unsaved_changes());
    }

    #[test]
    fn failed_autosave_keeps_tab_dirty_without_modal_error() {
        let note = TempNote::new();
        let dir = note.path().parent().unwrap().to_path_buf();
        fs::create_dir_all(&dir).unwrap();
        let mut workspace = Workspace::with_default_note(Some(note.path().to_path_buf()));
        // Point the tab at an unwritable directory path to simulate save failure.
        workspace.tabs[0].url = Some(dir);
        workspace.edit_selected("draft");
        assert!(workspace.flush_autosave());
        assert!(workspace.selected().has_unsaved_changes());
        assert!(!workspace.has_pending_autosave());
        assert!(workspace.error().is_none());
    }

    #[test]
    fn save_as_assigns_the_new_file() {
        let note = TempNote::new();
        let target = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        workspace.edit_selected("content");
        assert!(workspace.save_selected_as(target.path()));
        assert_eq!(workspace.selected().url.as_deref(), Some(target.path()));
        assert_eq!(fs::read_to_string(target.path()).unwrap(), "content");
    }

    #[test]
    fn save_as_refuses_a_file_open_in_another_tab() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "default");
        assert!(workspace.new_tab());
        workspace.edit_selected("second");
        assert!(!workspace.save_selected_as(note.path()));
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "default");
        assert!(workspace.error().is_some());
    }

    #[test]
    fn failed_save_keeps_the_tab_dirty() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        // A directory cannot be written as a file.
        let dir = note.path().parent().unwrap().to_path_buf();
        assert!(workspace.new_tab());
        workspace.edit_selected("draft");
        assert!(!workspace.save_selected_as(&dir));
        assert!(workspace.selected().has_unsaved_changes());
        assert!(workspace.error().is_some());
    }
}
