//! Native GTK 4 shell for PlainPad on Linux. It talks to the shared Rust core
//! through the same C ABI as the macOS and Windows shells (see core/src/ffi.rs);
//! this file only wires that state to GTK 4 widgets.

use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, EventControllerKey,
    FileChooserAction, FileChooserNative, FileFilter, Label, Orientation, PolicyType,
    PopoverMenuBar, ResponseType, ScrolledWindow, Separator, Settings, TextBuffer, TextView,
    Window, WrapMode,
};
use plainpad_core::ffi::{
    pp_config_dir, pp_free, pp_workspace_clear_error, pp_workspace_close, pp_workspace_create,
    pp_workspace_edit_selected, pp_workspace_flush_autosave, pp_workspace_free,
    pp_workspace_new_tab, pp_workspace_open, pp_workspace_save_selected,
    pp_workspace_save_selected_as, pp_workspace_select, pp_workspace_select_next,
    pp_workspace_select_number, pp_workspace_select_previous, pp_workspace_selected_text,
    pp_workspace_state, PpWorkspace,
};
use serde_json::Value;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const APP_ID: &str = "com.benjaminmishra.plainpad";

const TAB_BAR_CSS: &str = r#"
.plainpad-tabbar {
    padding: 6px 8px;
    background-color: @theme_bg_color;
}
.plainpad-tab {
    border-radius: 6px;
    padding: 2px 4px 2px 10px;
    border: 1px solid transparent;
}
.plainpad-tab.selected {
    background-color: @theme_base_color;
    border-color: @borders;
}
.plainpad-tab-select {
    padding: 2px 2px;
    min-height: 0;
    min-width: 0;
}
.plainpad-tab-close {
    padding: 2px 4px;
    min-height: 20px;
    min-width: 20px;
    opacity: 0.55;
}
.plainpad-tab.selected .plainpad-tab-close,
.plainpad-tab-close:hover {
    opacity: 1.0;
}
.plainpad-editor {
    font-family: monospace;
    font-size: 14px;
}
"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    fn name(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    fn parse(value: &str) -> Self {
        match value.trim() {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            _ => Theme::System,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CloseChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone)]
struct TabView {
    id: u64,
    title: String,
    label: String,
    dirty: bool,
    path: Option<PathBuf>,
}

impl TabView {
    fn from_json(value: &Value) -> Self {
        Self {
            id: value["id"].as_u64().unwrap_or(0),
            title: value["title"].as_str().unwrap_or("Untitled").to_string(),
            label: value["label"].as_str().unwrap_or("Untitled").to_string(),
            dirty: value["dirty"].as_bool().unwrap_or(false),
            path: value["path"].as_str().map(PathBuf::from),
        }
    }
}

/// Decoded snapshot of the core chrome state (see plainpad_core.h).
struct ShellState {
    tabs: Vec<TabView>,
    selected: usize,
    error: Option<String>,
    can_add_tab: bool,
    max_tabs: usize,
    autosave_delay_ms: u64,
    autosave_pending: bool,
}

impl ShellState {
    fn from_json(value: &Value) -> Self {
        Self {
            tabs: value["tabs"]
                .as_array()
                .map(|tabs| tabs.iter().map(TabView::from_json).collect())
                .unwrap_or_default(),
            selected: value["selected"].as_u64().unwrap_or(0) as usize,
            error: value["error"].as_str().map(str::to_owned),
            can_add_tab: value["can_add_tab"].as_bool().unwrap_or(true),
            max_tabs: value["max_tabs"].as_u64().unwrap_or(10) as usize,
            autosave_delay_ms: value["autosave_delay_ms"].as_u64().unwrap_or(400),
            autosave_pending: value["autosave_pending"].as_bool().unwrap_or(false),
        }
    }

    fn unavailable() -> Self {
        Self {
            tabs: Vec::new(),
            selected: 0,
            error: Some("The document core is unavailable.".to_string()),
            can_add_tab: false,
            max_tabs: 10,
            autosave_delay_ms: 400,
            autosave_pending: false,
        }
    }

    fn selected_tab(&self) -> Option<&TabView> {
        self.tabs.get(self.selected)
    }
}

struct WorkspaceHandle(*mut PpWorkspace);

impl Drop for WorkspaceHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                pp_workspace_flush_autosave(self.0);
                pp_workspace_free(self.0);
            }
        }
    }
}

struct Shell {
    window: ApplicationWindow,
    tab_strip: GtkBox,
    add_tab_button: Button,
    buffer: TextBuffer,
    workspace: WorkspaceHandle,
    state: ShellState,
    rendered_tabs: Vec<(u64, String)>,
    rendered_selected: Option<usize>,
    rendered_can_add_tab: Option<bool>,
    rendered_title: String,
    autosave_source: Option<glib::SourceId>,
    syncing: bool,
    allow_close: bool,
    dialog_open: bool,
}

type SharedShell = Rc<RefCell<Shell>>;

fn with_bytes<R>(text: &str, f: impl FnOnce(*const u8, usize) -> R) -> R {
    let bytes = text.as_bytes();
    f(bytes.as_ptr(), bytes.len())
}

fn with_path<R>(path: &Path, f: impl FnOnce(*const u8, usize) -> R) -> R {
    let bytes = path.as_os_str().as_bytes();
    f(bytes.as_ptr(), bytes.len())
}

fn read_state(workspace: *mut PpWorkspace) -> ShellState {
    let buffer = unsafe { pp_workspace_state(workspace) };
    if !buffer.ok {
        return ShellState::unavailable();
    }
    let bytes = unsafe { std::slice::from_raw_parts(buffer.ptr, buffer.len) };
    let value = serde_json::from_slice::<Value>(bytes).ok();
    unsafe { pp_free(buffer.ptr, buffer.len) };
    value
        .map(|value| ShellState::from_json(&value))
        .unwrap_or_else(ShellState::unavailable)
}

fn read_selected_text(workspace: *mut PpWorkspace) -> String {
    let slice = unsafe { pp_workspace_selected_text(workspace) };
    if !slice.ok || slice.len == 0 || slice.ptr.is_null() {
        return String::new();
    }
    let bytes = unsafe { std::slice::from_raw_parts(slice.ptr, slice.len) };
    String::from_utf8_lossy(bytes).into_owned()
}

fn config_dir() -> Option<PathBuf> {
    let buffer = pp_config_dir();
    if !buffer.ok {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(buffer.ptr, buffer.len) };
    let path = PathBuf::from(OsStr::from_bytes(bytes));
    unsafe { pp_free(buffer.ptr, buffer.len) };
    Some(path)
}

fn theme_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("theme.txt"))
}

fn load_theme() -> Theme {
    theme_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|value| Theme::parse(&value))
        .unwrap_or(Theme::System)
}

fn persist_theme(theme: Theme) {
    if let Some(path) = theme_path() {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).ok();
        }
        fs::write(path, theme.name()).ok();
    }
}

fn apply_theme(theme: Theme) {
    let Some(settings) = Settings::default() else {
        return;
    };
    match theme {
        Theme::System => settings.reset_property("gtk-application-prefer-dark-theme"),
        Theme::Light => settings.set_gtk_application_prefer_dark_theme(false),
        Theme::Dark => settings.set_gtk_application_prefer_dark_theme(true),
    }
}

fn install_css() {
    let provider = CssProvider::new();
    provider.load_from_data(TAB_BAR_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn cancel_autosave(shell: &mut Shell) {
    if let Some(source) = shell.autosave_source.take() {
        source.remove();
    }
}

fn schedule_autosave(shared: &SharedShell) {
    let delay_ms = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        shell.state.autosave_delay_ms
    };
    let weak = Rc::downgrade(shared);
    let source = glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
        if let Some(shared) = weak.upgrade() {
            {
                let mut shell = shared.borrow_mut();
                shell.autosave_source = None;
            }
            flush_autosave(&shared);
        }
    });
    shared.borrow_mut().autosave_source = Some(source);
}

fn flush_autosave(shared: &SharedShell) {
    let changed = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        unsafe { pp_workspace_flush_autosave(shell.workspace.0) }
    };
    if changed {
        refresh(shared, false);
    }
}

/// Differentially refreshes chrome (tab strip, new-tab button, window title)
/// from the core state. Editor text is only overwritten when `sync_editor` is
/// set, keeping typing fast and preserving the caret.
fn refresh(shared: &SharedShell, sync_editor: bool) {
    let (tabs_snapshot, selected, can_add_tab, title, next_text) = {
        let mut shell = shared.borrow_mut();
        shell.state = read_state(shell.workspace.0);

        let tabs_snapshot: Vec<(u64, String)> = shell
            .state
            .tabs
            .iter()
            .map(|tab| (tab.id, tab.label.clone()))
            .collect();
        let selected = shell.state.selected;
        let can_add_tab = shell.state.can_add_tab;
        let label = shell
            .state
            .selected_tab()
            .map(|tab| tab.label.as_str())
            .unwrap_or("Untitled");
        let title = format!("PlainPad - {label}");
        let next_text = sync_editor.then(|| read_selected_text(shell.workspace.0));

        (tabs_snapshot, selected, can_add_tab, title, next_text)
    };

    let rebuild_tabs = {
        let shell = shared.borrow();
        shell.rendered_tabs != tabs_snapshot || shell.rendered_selected != Some(selected)
    };

    if rebuild_tabs {
        let tab_strip = shared.borrow().tab_strip.clone();
        while let Some(child) = tab_strip.first_child() {
            tab_strip.remove(&child);
        }
        for (index, (_, label)) in tabs_snapshot.iter().enumerate() {
            let tab_box = GtkBox::new(Orientation::Horizontal, 4);
            tab_box.add_css_class("plainpad-tab");
            if index == selected {
                tab_box.add_css_class("selected");
            }

            let select_btn = Button::with_label(label);
            select_btn.set_has_frame(false);
            select_btn.add_css_class("plainpad-tab-select");
            {
                let shared = Rc::clone(shared);
                select_btn.connect_clicked(move |_| {
                    select_tab(&shared, index);
                });
            }

            let close_btn = Button::from_icon_name("window-close-symbolic");
            close_btn.set_has_frame(false);
            close_btn.set_tooltip_text(Some("Close Tab"));
            close_btn.add_css_class("plainpad-tab-close");
            {
                let shared = Rc::clone(shared);
                close_btn.connect_clicked(move |_| {
                    request_close(&shared, index);
                });
            }

            tab_box.append(&select_btn);
            tab_box.append(&close_btn);
            tab_strip.append(&tab_box);
        }

        let mut shell = shared.borrow_mut();
        shell.rendered_tabs = tabs_snapshot;
        shell.rendered_selected = Some(selected);
    }

    let mut shell = shared.borrow_mut();
    if shell.rendered_can_add_tab != Some(can_add_tab) {
        shell.add_tab_button.set_sensitive(can_add_tab);
        shell.rendered_can_add_tab = Some(can_add_tab);
    }

    if shell.rendered_title != title {
        shell.window.set_title(Some(&title));
        shell.rendered_title = title;
    }

    if let Some(text) = next_text {
        shell.syncing = true;
        shell.buffer.set_text(&text);
        shell.syncing = false;
    }
}

fn show_error(shared: &SharedShell) {
    let error = {
        let shell = shared.borrow();
        shell.state.error.clone()
    };
    let Some(message) = error else {
        return;
    };
    {
        let shell = shared.borrow();
        unsafe { pp_workspace_clear_error(shell.workspace.0) };
    }
    refresh(shared, false);

    let parent = shared.borrow().window.clone();
    let dialog = Window::builder()
        .title("Something Went Wrong")
        .transient_for(&parent)
        .modal(true)
        .resizable(false)
        .default_width(360)
        .build();

    let content = GtkBox::new(Orientation::Vertical, 14);
    content.set_margin_top(20);
    content.set_margin_bottom(16);
    content.set_margin_start(20);
    content.set_margin_end(20);

    let label = Label::new(Some(&message));
    label.set_wrap(true);
    label.set_xalign(0.0);
    content.append(&label);

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    actions.set_halign(gtk4::Align::End);
    let ok = Button::with_label("OK");
    ok.add_css_class("suggested-action");
    {
        let dialog = dialog.clone();
        ok.connect_clicked(move |_| dialog.close());
    }
    actions.append(&ok);
    content.append(&actions);

    let key = EventControllerKey::new();
    {
        let dialog = dialog.clone();
        key.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gdk::Key::Escape || keyval == gdk::Key::Return {
                dialog.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    dialog.add_controller(key);
    dialog.set_child(Some(&content));
    dialog.set_default_widget(Some(&ok));
    dialog.present();
}

fn prompt_save_changes(
    shared: &SharedShell,
    title: &str,
    on_choice: impl FnOnce(CloseChoice) + 'static,
) {
    let parent = shared.borrow().window.clone();
    let dialog = Window::builder()
        .title("PlainPad")
        .transient_for(&parent)
        .modal(true)
        .resizable(false)
        .default_width(380)
        .build();

    let content = GtkBox::new(Orientation::Vertical, 12);
    content.set_margin_top(20);
    content.set_margin_bottom(16);
    content.set_margin_start(20);
    content.set_margin_end(20);

    let heading = Label::new(None);
    heading.set_markup(&format!(
        "<b>Save changes to “{}”?</b>",
        glib::markup_escape_text(title)
    ));
    heading.set_wrap(true);
    heading.set_xalign(0.0);
    content.append(&heading);

    let body = Label::new(Some("Your changes will be lost if you don’t save them."));
    body.set_wrap(true);
    body.set_xalign(0.0);
    content.append(&body);

    let callback: Rc<RefCell<Option<Box<dyn FnOnce(CloseChoice)>>>> =
        Rc::new(RefCell::new(Some(Box::new(on_choice))));

    let finish = |cb: &Rc<RefCell<Option<Box<dyn FnOnce(CloseChoice)>>>>,
                  dialog: &Window,
                  choice: CloseChoice| {
        if let Some(func) = cb.borrow_mut().take() {
            dialog.close();
            func(choice);
        }
    };

    let actions = GtkBox::new(Orientation::Horizontal, 8);
    actions.set_halign(gtk4::Align::End);
    actions.set_margin_top(6);

    let discard_btn = Button::with_label("Don’t Save");
    discard_btn.add_css_class("destructive-action");
    {
        let cb = Rc::clone(&callback);
        let dialog = dialog.clone();
        discard_btn.connect_clicked(move |_| finish(&cb, &dialog, CloseChoice::Discard));
    }

    let cancel_btn = Button::with_label("Cancel");
    {
        let cb = Rc::clone(&callback);
        let dialog = dialog.clone();
        cancel_btn.connect_clicked(move |_| finish(&cb, &dialog, CloseChoice::Cancel));
    }

    let save_btn = Button::with_label("Save…");
    save_btn.add_css_class("suggested-action");
    {
        let cb = Rc::clone(&callback);
        let dialog = dialog.clone();
        save_btn.connect_clicked(move |_| finish(&cb, &dialog, CloseChoice::Save));
    }

    actions.append(&discard_btn);
    actions.append(&cancel_btn);
    actions.append(&save_btn);
    content.append(&actions);

    {
        let cb = Rc::clone(&callback);
        dialog.connect_close_request(move |_| {
            if let Some(func) = cb.borrow_mut().take() {
                func(CloseChoice::Cancel);
            }
            glib::Propagation::Proceed
        });
    }

    let key = EventControllerKey::new();
    {
        let cb = Rc::clone(&callback);
        let dialog = dialog.clone();
        key.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gdk::Key::Escape {
                finish(&cb, &dialog, CloseChoice::Cancel);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    dialog.add_controller(key);

    dialog.set_child(Some(&content));
    dialog.set_default_widget(Some(&save_btn));
    dialog.present();
}

#[allow(deprecated)]
fn open_file_dialog(shared: &SharedShell) {
    let parent = shared.borrow().window.clone();
    let dialog = FileChooserNative::new(
        Some("Open Note"),
        Some(&parent),
        FileChooserAction::Open,
        Some("Open"),
        Some("Cancel"),
    );

    let text_filter = FileFilter::new();
    text_filter.set_name(Some("Text Files"));
    text_filter.add_mime_type("text/plain");
    text_filter.add_pattern("*.txt");
    text_filter.add_pattern("*.md");
    text_filter.add_pattern("*.text");
    dialog.add_filter(&text_filter);

    let all_filter = FileFilter::new();
    all_filter.set_name(Some("All Files"));
    all_filter.add_pattern("*");
    dialog.add_filter(&all_filter);

    let holder: Rc<RefCell<Option<FileChooserNative>>> =
        Rc::new(RefCell::new(Some(dialog.clone())));
    let holder_cb = Rc::clone(&holder);
    let shared = Rc::clone(shared);

    dialog.connect_response(move |dialog, response| {
        if response == ResponseType::Accept {
            if let Some(path) = dialog.file().and_then(|file| file.path()) {
                open_path(&shared, &path);
            }
        }
        dialog.hide();
        *holder_cb.borrow_mut() = None;
    });
    dialog.show();
}

#[allow(deprecated)]
fn save_file_dialog(
    shared: &SharedShell,
    suggested_name: &str,
    on_result: impl FnOnce(Option<PathBuf>) + 'static,
) {
    let parent = shared.borrow().window.clone();
    let dialog = FileChooserNative::new(
        Some("Save Note"),
        Some(&parent),
        FileChooserAction::Save,
        Some("Save"),
        Some("Cancel"),
    );
    dialog.set_current_name(suggested_name);

    let text_filter = FileFilter::new();
    text_filter.set_name(Some("Text Files"));
    text_filter.add_mime_type("text/plain");
    text_filter.add_pattern("*.txt");
    dialog.add_filter(&text_filter);

    let all_filter = FileFilter::new();
    all_filter.set_name(Some("All Files"));
    all_filter.add_pattern("*");
    dialog.add_filter(&all_filter);

    let holder: Rc<RefCell<Option<FileChooserNative>>> =
        Rc::new(RefCell::new(Some(dialog.clone())));
    let holder_cb = Rc::clone(&holder);
    let callback: Rc<RefCell<Option<Box<dyn FnOnce(Option<PathBuf>)>>>> =
        Rc::new(RefCell::new(Some(Box::new(on_result))));

    dialog.connect_response(move |dialog, response| {
        let path = if response == ResponseType::Accept {
            dialog.file().and_then(|file| file.path())
        } else {
            None
        };
        dialog.hide();
        *holder_cb.borrow_mut() = None;
        if let Some(func) = callback.borrow_mut().take() {
            func(path);
        }
    });
    dialog.show();
}

fn new_tab(shared: &SharedShell) {
    let added = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        unsafe { pp_workspace_new_tab(shell.workspace.0) }
    };
    refresh(shared, added);
    show_error(shared);
}

fn open_path(shared: &SharedShell, path: &Path) {
    let opened = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        with_path(path, |ptr, len| unsafe {
            pp_workspace_open(shell.workspace.0, ptr, len)
        })
    };
    refresh(shared, opened);
    show_error(shared);
}

fn select_tab(shared: &SharedShell, index: usize) {
    let should_switch = {
        let mut shell = shared.borrow_mut();
        if index >= shell.state.tabs.len() || index == shell.state.selected {
            false
        } else {
            cancel_autosave(&mut shell);
            unsafe { pp_workspace_select(shell.workspace.0, index) };
            true
        }
    };
    if should_switch {
        refresh(shared, true);
    }
}

fn select_tab_number(shared: &SharedShell, number: usize) {
    let should_switch = {
        let mut shell = shared.borrow_mut();
        if number == 0 || number > shell.state.tabs.len() || number - 1 == shell.state.selected {
            false
        } else {
            cancel_autosave(&mut shell);
            unsafe { pp_workspace_select_number(shell.workspace.0, number) };
            true
        }
    };
    if should_switch {
        refresh(shared, true);
    }
}

fn select_next_tab(shared: &SharedShell) {
    let should_switch = {
        let mut shell = shared.borrow_mut();
        if shell.state.tabs.len() <= 1 {
            false
        } else {
            cancel_autosave(&mut shell);
            unsafe { pp_workspace_select_next(shell.workspace.0) };
            true
        }
    };
    if should_switch {
        refresh(shared, true);
    }
}

fn select_previous_tab(shared: &SharedShell) {
    let should_switch = {
        let mut shell = shared.borrow_mut();
        if shell.state.tabs.len() <= 1 {
            false
        } else {
            cancel_autosave(&mut shell);
            unsafe { pp_workspace_select_previous(shell.workspace.0) };
            true
        }
    };
    if should_switch {
        refresh(shared, true);
    }
}

fn save_selected_as(shared: &SharedShell, on_done: impl FnOnce(bool) + 'static) {
    let suggested = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        shell
            .state
            .selected_tab()
            .and_then(|tab| tab.path.as_ref())
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled.txt".to_string())
    };
    let shared_cb = Rc::clone(shared);
    save_file_dialog(shared, &suggested, move |path| {
        let Some(path) = path else {
            on_done(false);
            return;
        };
        let saved = {
            let shell = shared_cb.borrow();
            with_path(&path, |ptr, len| unsafe {
                pp_workspace_save_selected_as(shell.workspace.0, ptr, len)
            })
        };
        refresh(&shared_cb, false);
        show_error(&shared_cb);
        on_done(saved);
    });
}

fn save_selected_or_prompt(shared: &SharedShell, on_done: impl FnOnce(bool) + 'static) {
    let has_path = {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        shell
            .state
            .selected_tab()
            .and_then(|tab| tab.path.as_ref())
            .is_some()
    };
    if has_path {
        let saved = {
            let shell = shared.borrow();
            unsafe { pp_workspace_save_selected(shell.workspace.0) }
        };
        refresh(shared, false);
        show_error(shared);
        on_done(saved);
    } else {
        save_selected_as(shared, on_done);
    }
}

fn close_tab_immediately(shared: &SharedShell, index: usize) {
    let previous_id = shared.borrow().state.selected_tab().map(|tab| tab.id);
    {
        let mut shell = shared.borrow_mut();
        cancel_autosave(&mut shell);
        unsafe { pp_workspace_close(shell.workspace.0, index) };
    }
    refresh(shared, false);
    let next_id = shared.borrow().state.selected_tab().map(|tab| tab.id);
    if next_id != previous_id {
        refresh(shared, true);
    }
}

fn request_close(shared: &SharedShell, index: usize) {
    flush_autosave(shared);
    let tab = {
        let shell = shared.borrow();
        shell.state.tabs.get(index).cloned()
    };
    let Some(tab) = tab else {
        return;
    };
    if !tab.dirty {
        close_tab_immediately(shared, index);
        return;
    }

    select_tab(shared, index);
    let shared_cb = Rc::clone(shared);
    prompt_save_changes(shared, &tab.title, move |choice| match choice {
        CloseChoice::Save => {
            let shared_after = Rc::clone(&shared_cb);
            save_selected_or_prompt(&shared_cb, move |saved| {
                if saved {
                    close_tab_immediately(&shared_after, index);
                }
            });
        }
        CloseChoice::Discard => close_tab_immediately(&shared_cb, index),
        CloseChoice::Cancel => {}
    });
}

fn confirm_quit_from(shared: &SharedShell, start_index: usize) {
    let next_dirty = {
        let shell = shared.borrow();
        shell
            .state
            .tabs
            .iter()
            .enumerate()
            .skip(start_index)
            .find(|(_, tab)| tab.dirty)
            .map(|(index, tab)| (index, tab.title.clone()))
    };

    let Some((index, title)) = next_dirty else {
        let window = {
            let mut shell = shared.borrow_mut();
            shell.dialog_open = false;
            shell.allow_close = true;
            shell.window.clone()
        };
        window.close();
        return;
    };

    select_tab(shared, index);
    let shared_cb = Rc::clone(shared);
    prompt_save_changes(shared, &title, move |choice| match choice {
        CloseChoice::Save => {
            let shared_after = Rc::clone(&shared_cb);
            save_selected_or_prompt(&shared_cb, move |saved| {
                if saved {
                    confirm_quit_from(&shared_after, index + 1);
                } else {
                    shared_after.borrow_mut().dialog_open = false;
                }
            });
        }
        CloseChoice::Discard => confirm_quit_from(&shared_cb, index + 1),
        CloseChoice::Cancel => {
            shared_cb.borrow_mut().dialog_open = false;
        }
    });
}

fn confirm_quit(shared: &SharedShell) {
    if shared.borrow().dialog_open {
        return;
    }
    shared.borrow_mut().dialog_open = true;
    flush_autosave(shared);
    confirm_quit_from(shared, 0);
}

fn build_menu_model(max_tabs: usize) -> gio::Menu {
    let menubar = gio::Menu::new();

    let file = gio::Menu::new();
    file.append(Some("New Tab"), Some("app.new-tab"));
    file.append(Some("Open…"), Some("app.open"));
    let file_save = gio::Menu::new();
    file_save.append(Some("Save"), Some("app.save"));
    file_save.append(Some("Save As…"), Some("app.save-as"));
    file.append_section(None, &file_save);
    let file_close = gio::Menu::new();
    file_close.append(Some("Close Tab"), Some("app.close-tab"));
    file_close.append(Some("Quit"), Some("app.quit"));
    file.append_section(None, &file_close);
    menubar.append_submenu(Some("File"), &file);

    let tab_menu = gio::Menu::new();
    tab_menu.append(Some("Next Tab"), Some("app.next-tab"));
    tab_menu.append(Some("Previous Tab"), Some("app.prev-tab"));
    let tab_numbers = gio::Menu::new();
    for number in 1..=max_tabs.max(1) {
        let action = format!("app.tab-{number}");
        let label = format!("Tab {number}");
        tab_numbers.append(Some(&label), Some(&action));
    }
    tab_menu.append_section(None, &tab_numbers);
    menubar.append_submenu(Some("Tab"), &tab_menu);

    let view = gio::Menu::new();
    let theme = gio::Menu::new();
    theme.append(Some("System"), Some("app.theme::system"));
    theme.append(Some("Light"), Some("app.theme::light"));
    theme.append(Some("Dark"), Some("app.theme::dark"));
    view.append_submenu(Some("Theme"), &theme);
    menubar.append_submenu(Some("View"), &view);

    menubar
}

fn install_actions(app: &Application, shared: &SharedShell, max_tabs: usize, initial_theme: Theme) {
    let add_action = |name: &str, accels: &[&str], handler: Box<dyn Fn(&SharedShell)>| {
        let action = gio::SimpleAction::new(name, None);
        let shared = Rc::clone(shared);
        action.connect_activate(move |_, _| handler(&shared));
        app.add_action(&action);
        if !accels.is_empty() {
            app.set_accels_for_action(&format!("app.{name}"), accels);
        }
    };

    add_action("new-tab", &["<Primary>t"], Box::new(new_tab));
    add_action("open", &["<Primary>o"], Box::new(open_file_dialog));
    add_action(
        "save",
        &["<Primary>s"],
        Box::new(|shared| save_selected_or_prompt(shared, |_| {})),
    );
    add_action(
        "save-as",
        &["<Primary><Shift>s"],
        Box::new(|shared| save_selected_as(shared, |_| {})),
    );
    add_action(
        "close-tab",
        &["<Primary>w"],
        Box::new(|shared| {
            let selected = shared.borrow().state.selected;
            request_close(shared, selected);
        }),
    );
    add_action("quit", &["<Primary>q"], Box::new(confirm_quit));
    add_action(
        "next-tab",
        &["<Primary>Tab", "<Primary>bracketright"],
        Box::new(select_next_tab),
    );
    add_action(
        "prev-tab",
        &["<Primary><Shift>Tab", "<Primary>bracketleft"],
        Box::new(select_previous_tab),
    );

    for number in 1..=max_tabs.max(1) {
        let name = format!("tab-{number}");
        let accel = match number {
            1..=9 => Some(format!("<Primary>{number}")),
            10 => Some("<Primary>0".to_string()),
            _ => None,
        };
        let action = gio::SimpleAction::new(&name, None);
        let shared = Rc::clone(shared);
        action.connect_activate(move |_, _| select_tab_number(&shared, number));
        app.add_action(&action);
        if let Some(accel) = accel {
            app.set_accels_for_action(&format!("app.{name}"), &[&accel]);
        }
    }

    let theme_action = gio::SimpleAction::new_stateful(
        "theme",
        Some(glib::VariantTy::STRING),
        &initial_theme.name().to_variant(),
    );
    theme_action.connect_activate(move |action, param| {
        if let Some(value) = param.and_then(|variant| variant.str()) {
            let theme = Theme::parse(value);
            action.set_state(&theme.name().to_variant());
            persist_theme(theme);
            apply_theme(theme);
        }
    });
    app.add_action(&theme_action);
}

fn ensure_shell(app: &Application, slot: &Rc<RefCell<Option<SharedShell>>>) -> SharedShell {
    if let Some(existing) = slot.borrow().as_ref() {
        return Rc::clone(existing);
    }

    install_css();
    let initial_theme = load_theme();
    apply_theme(initial_theme);

    let workspace_ptr = pp_workspace_create();
    let initial_state = read_state(workspace_ptr);
    let max_tabs = initial_state.max_tabs;

    let window = ApplicationWindow::builder()
        .application(app)
        .title("PlainPad")
        .default_width(900)
        .default_height(640)
        .build();
    window.set_size_request(560, 380);

    let root = GtkBox::new(Orientation::Vertical, 0);

    let menubar = PopoverMenuBar::from_model(Some(&build_menu_model(max_tabs)));
    root.append(&menubar);

    let tab_row = GtkBox::new(Orientation::Horizontal, 4);
    tab_row.add_css_class("plainpad-tabbar");

    let tab_strip = GtkBox::new(Orientation::Horizontal, 4);
    let tab_scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Automatic)
        .vscrollbar_policy(PolicyType::Never)
        .hexpand(true)
        .child(&tab_strip)
        .build();

    let add_tab_button = Button::from_icon_name("list-add-symbolic");
    add_tab_button.set_has_frame(false);
    add_tab_button.set_tooltip_text(Some("New Tab"));

    tab_row.append(&tab_scroller);
    tab_row.append(&add_tab_button);
    root.append(&tab_row);
    root.append(&Separator::new(Orientation::Horizontal));

    let buffer = TextBuffer::new(None);
    let editor = TextView::with_buffer(&buffer);
    editor.set_monospace(true);
    editor.set_wrap_mode(WrapMode::WordChar);
    editor.set_top_margin(12);
    editor.set_bottom_margin(12);
    editor.set_left_margin(14);
    editor.set_right_margin(14);
    editor.add_css_class("plainpad-editor");

    let editor_scroller = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Automatic)
        .vscrollbar_policy(PolicyType::Automatic)
        .hexpand(true)
        .vexpand(true)
        .child(&editor)
        .build();
    root.append(&editor_scroller);

    window.set_child(Some(&root));

    let shared = Rc::new(RefCell::new(Shell {
        window: window.clone(),
        tab_strip,
        add_tab_button: add_tab_button.clone(),
        buffer: buffer.clone(),
        workspace: WorkspaceHandle(workspace_ptr),
        state: initial_state,
        rendered_tabs: Vec::new(),
        rendered_selected: None,
        rendered_can_add_tab: None,
        rendered_title: String::new(),
        autosave_source: None,
        syncing: false,
        allow_close: false,
        dialog_open: false,
    }));

    install_actions(app, &shared, max_tabs, initial_theme);

    {
        let shared = Rc::clone(&shared);
        add_tab_button.connect_clicked(move |_| new_tab(&shared));
    }

    {
        let shared = Rc::clone(&shared);
        buffer.connect_changed(move |buffer| {
            let text = {
                let shell = shared.borrow();
                if shell.syncing {
                    return;
                }
                let (start, end) = buffer.bounds();
                buffer.text(&start, &end, false).to_string()
            };
            let chrome_changed = {
                let shell = shared.borrow();
                with_bytes(&text, |ptr, len| unsafe {
                    pp_workspace_edit_selected(shell.workspace.0, ptr, len)
                })
            };
            if chrome_changed {
                refresh(&shared, false);
            }
            if shared.borrow().state.autosave_pending {
                schedule_autosave(&shared);
            } else {
                let mut shell = shared.borrow_mut();
                cancel_autosave(&mut shell);
            }
        });
    }

    {
        let shared = Rc::clone(&shared);
        window.connect_is_active_notify(move |window| {
            if !window.is_active() {
                flush_autosave(&shared);
            }
        });
    }

    {
        let shared = Rc::clone(&shared);
        window.connect_close_request(move |_| {
            if shared.borrow().allow_close {
                let mut shell = shared.borrow_mut();
                cancel_autosave(&mut shell);
                unsafe { pp_workspace_flush_autosave(shell.workspace.0) };
                glib::Propagation::Proceed
            } else {
                confirm_quit(&shared);
                glib::Propagation::Stop
            }
        });
    }

    refresh(&shared, true);
    editor.grab_focus();
    *slot.borrow_mut() = Some(Rc::clone(&shared));
    shared
}

fn main() -> glib::ExitCode {
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    let shell_slot: Rc<RefCell<Option<SharedShell>>> = Rc::new(RefCell::new(None));

    {
        let slot = Rc::clone(&shell_slot);
        app.connect_activate(move |app| {
            let shared = ensure_shell(app, &slot);
            shared.borrow().window.present();
            show_error(&shared);
        });
    }

    {
        let slot = Rc::clone(&shell_slot);
        app.connect_open(move |app, files, _| {
            let shared = ensure_shell(app, &slot);
            for file in files {
                if let Some(path) = file.path() {
                    open_path(&shared, &path);
                }
            }
            shared.borrow().window.present();
        });
    }

    app.run()
}
