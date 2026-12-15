//! The document model shared by every UI shell: open tabs, selection,
//! autosave and error reporting.

use crate::note;
use std::path::{Path, PathBuf};

pub const MAX_TABS: usize = 10;

#[derive(Debug)]
pub struct Tab {
    pub id: u64,
    pub text: String,
    pub url: Option<PathBuf>,
    saved_text: String,
}

impl Tab {
    fn new(id: u64, text: String, url: Option<PathBuf>) -> Self {
        Self {
            id,
            saved_text: text.clone(),
            text,
            url,
        }
    }

    pub fn display_name(&self) -> String {
        self.url
            .as_ref()
            .and_then(|url| url.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    /// Name for the tab strip and window title, marked when unsaved.
    pub fn label(&self) -> String {
        if self.has_unsaved_changes() {
            format!("{} *", self.display_name())
        } else {
            self.display_name()
        }
    }

    /// True when closing would lose text: never-saved buffers and buffers
    /// whose last save failed.
    pub fn has_unsaved_changes(&self) -> bool {
        self.text != self.saved_text
    }

    fn mark_saved(&mut self) {
        self.saved_text = self.text.clone();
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

    pub fn new_tab(&mut self) -> bool {
        if !self.can_add_tab() {
            self.error = Some(limit_message());
            return false;
        }
        let tab = Tab::new(self.take_id(), String::new(), None);
        self.append(tab);
        true
    }

    /// Opens a file in a new tab, or selects its tab when already open.
    pub fn open(&mut self, path: &Path) -> bool {
        if let Some(index) = self.tabs.iter().position(|tab| tab.url.as_deref() == Some(path)) {
            self.selected = index;
            return true;
        }
        if !self.can_add_tab() {
            self.error = Some(limit_message());
            return false;
        }
        match note::load_text(path) {
            Ok(Some(text)) => {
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
        } else if self.selected >= self.tabs.len() {
            self.selected = self.tabs.len() - 1;
        }
    }

    pub fn select(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.selected = index;
        }
    }

    /// Selects the tab shown as `number`, counting from 1 like the menus.
    pub fn select_number(&mut self, number: usize) {
        if number >= 1 && number <= self.tabs.len() {
            self.selected = number - 1;
        }
    }

    pub fn select_next(&mut self) {
        self.selected = (self.selected + 1) % self.tabs.len();
    }

    pub fn select_previous(&mut self) {
        self.selected = (self.selected + self.tabs.len() - 1) % self.tabs.len();
    }

    /// Replaces the selected buffer's text and autosaves it.
    pub fn edit_selected(&mut self, text: &str) -> bool {
        self.tabs[self.selected].text.clear();
        self.tabs[self.selected].text.push_str(text);
        self.save_selected()
    }

    /// Saves the selected tab to its file. Untitled tabs are left alone.
    pub fn save_selected(&mut self) -> bool {
        match self.tabs[self.selected].url.clone() {
            Some(url) => self.save_selected_to(&url),
            None => false,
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
    fn editing_autosaves_to_the_file() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "old");
        workspace.edit_selected("typed");
        assert_eq!(fs::read_to_string(note.path()).unwrap(), "typed");
        assert!(!workspace.selected().has_unsaved_changes());
    }

    #[test]
    fn editing_an_untitled_tab_keeps_it_dirty() {
        let note = TempNote::new();
        let mut workspace = workspace_with(&note, "");
        assert!(workspace.new_tab());
        assert!(!workspace.edit_selected("draft"));
        assert!(workspace.selected().has_unsaved_changes());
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
