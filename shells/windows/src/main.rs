#![windows_subsystem = "windows"]

//! Native Win32 shell for PlainPad. It talks to the shared Rust core through
//! the same C ABI as the SwiftUI shell (see src/ffi.rs in the core crate);
//! this file only wires that state to Windows controls.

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
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, InvalidateRect, SetBkColor, SetTextColor, UpdateWindow, HBRUSH,
    HDC,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, NMHDR, TCIF_TEXT, TCITEMW,
    TCM_DELETEITEM, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW, TCN_SELCHANGE,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateAcceleratorTableW, CreateMenu, CreateWindowExW, DefWindowProcW,
    DestroyAcceleratorTable, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowTextLengthW, GetWindowTextW, KillTimer, LoadCursorW, MessageBoxW, MoveWindow,
    PostQuitMessage, RegisterClassW, SendMessageW, SetTimer, SetWindowTextW, ShowWindow,
    TranslateAcceleratorW, TranslateMessage, ACCEL, CW_USEDEFAULT, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_WANTRETURN, FCONTROL, FSHIFT, FVIRTKEY, HACCEL, HMENU, IDC_ARROW, IDNO, IDYES,
    MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNOCANCEL, MF_STRING, MSG, SW_SHOW, WA_INACTIVE,
    WINDOW_EX_STYLE, WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_NOTIFY,
    WM_SIZE, WM_TIMER, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};

const ID_NEW_TAB: usize = 1001;
const ID_OPEN: usize = 1002;
const ID_SAVE: usize = 1003;
const ID_SAVE_AS: usize = 1004;
const ID_CLOSE_TAB: usize = 1005;
const ID_NEXT_TAB: usize = 1006;
const ID_PREV_TAB: usize = 1007;
const ID_THEME_SYSTEM: usize = 1008;
const ID_THEME_LIGHT: usize = 1009;
const ID_THEME_DARK: usize = 1010;
const ID_QUIT: usize = 1011;
const ID_TAB_FIRST: usize = 1100;

const AUTOSAVE_TIMER_ID: usize = 1;
const EN_CHANGE: u32 = 0x0300;
const EM_SETLIMITTEXT: u32 = 0x00C5;

#[derive(Clone, Copy, PartialEq)]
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

    fn is_dark(self) -> bool {
        match self {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::System => system_prefers_dark(),
        }
    }
}

struct TabView {
    title: String,
    label: String,
    dirty: bool,
    path: Option<PathBuf>,
}

impl TabView {
    fn from_json(value: &Value) -> Self {
        Self {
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
    autosave_delay_ms: u32,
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
            autosave_delay_ms: value["autosave_delay_ms"].as_u64().unwrap_or(400) as u32,
            autosave_pending: value["autosave_pending"].as_bool().unwrap_or(false),
        }
    }

    fn unavailable() -> Self {
        Self {
            tabs: Vec::new(),
            selected: 0,
            error: Some("The document core is unavailable.".to_string()),
            autosave_delay_ms: 400,
            autosave_pending: false,
        }
    }

    fn selected_tab(&self) -> Option<&TabView> {
        self.tabs.get(self.selected)
    }
}

struct App {
    window: HWND,
    tab_control: HWND,
    editor: HWND,
    workspace: *mut PpWorkspace,
    state: ShellState,
    rendered_labels: Vec<String>,
    rendered_selected: Option<usize>,
    rendered_title: String,
    theme: Theme,
    editor_brush: HBRUSH,
    editor_background: COLORREF,
    editor_foreground: COLORREF,
    syncing: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.borrow_mut().as_mut().map(f))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn window_text(hwnd: HWND) -> String {
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; length as usize + 1];
    let written = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..written.max(0) as usize])
}

fn rgb(red: u8, green: u8, blue: u8) -> COLORREF {
    red as u32 | (green as u32) << 8 | (blue as u32) << 16
}

fn with_bytes<R>(text: &str, f: impl FnOnce(*const u8, usize) -> R) -> R {
    let bytes = text.as_bytes();
    f(bytes.as_ptr(), bytes.len())
}

fn with_path<R>(path: &Path, f: impl FnOnce(*const u8, usize) -> R) -> R {
    let text = path.to_string_lossy().into_owned();
    with_bytes(&text, f)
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

fn selected_text_wide(workspace: *mut PpWorkspace) -> Vec<u16> {
    let slice = unsafe { pp_workspace_selected_text(workspace) };
    if !slice.ok || slice.len == 0 || slice.ptr.is_null() {
        return vec![0];
    }
    let bytes = unsafe { std::slice::from_raw_parts(slice.ptr, slice.len) };
    match std::str::from_utf8(bytes) {
        Ok(text) => wide(text),
        Err(_) => wide(&String::from_utf8_lossy(bytes)),
    }
}

fn config_dir() -> Option<PathBuf> {
    let buffer = pp_config_dir();
    if !buffer.ok {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(buffer.ptr, buffer.len) };
    let path = PathBuf::from(String::from_utf8_lossy(bytes).into_owned());
    unsafe { pp_free(buffer.ptr, buffer.len) };
    Some(path)
}

fn schedule_autosave(app: &App) {
    unsafe {
        SetTimer(
            app.window,
            AUTOSAVE_TIMER_ID,
            app.state.autosave_delay_ms,
            None,
        );
    }
}

fn cancel_autosave(app: &App) {
    unsafe {
        KillTimer(app.window, AUTOSAVE_TIMER_ID);
    }
}

fn flush_autosave(app: &mut App) {
    cancel_autosave(app);
    if unsafe { pp_workspace_flush_autosave(app.workspace) } {
        refresh(app, false);
    }
}

/// Differentially updates the tab strip and window title from core state.
/// The editor text is only overwritten when `sync_editor` is set, so typing
/// keeps its caret and avoids redundant Win32 control churn.
fn refresh(app: &mut App, sync_editor: bool) {
    app.state = read_state(app.workspace);
    app.syncing = true;
    unsafe {
        let new_len = app.state.tabs.len();
        let old_len = app.rendered_labels.len();

        // Remove excess tabs from the end.
        for index in (new_len..old_len).rev() {
            SendMessageW(app.tab_control, TCM_DELETEITEM, index, 0);
        }
        app.rendered_labels.truncate(new_len);

        // Update changed labels in place; append newly created tabs.
        for (index, tab) in app.state.tabs.iter().enumerate() {
            let needs_insert = index >= app.rendered_labels.len();
            let needs_update = !needs_insert && app.rendered_labels[index] != tab.label;
            if needs_insert || needs_update {
                let mut label = wide(&tab.label);
                let mut item = TCITEMW {
                    mask: TCIF_TEXT,
                    dwState: 0,
                    dwStateMask: 0,
                    pszText: label.as_mut_ptr(),
                    cchTextMax: 0,
                    iImage: 0,
                    lParam: 0,
                };
                let message = if needs_insert {
                    TCM_INSERTITEMW
                } else {
                    TCM_SETITEMW
                };
                SendMessageW(
                    app.tab_control,
                    message,
                    index,
                    &mut item as *mut TCITEMW as isize,
                );
                if needs_insert {
                    app.rendered_labels.push(tab.label.clone());
                } else {
                    app.rendered_labels[index] = tab.label.clone();
                }
            }
        }

        if app.rendered_selected != Some(app.state.selected) || old_len != new_len {
            SendMessageW(app.tab_control, TCM_SETCURSEL, app.state.selected, 0);
            app.rendered_selected = Some(app.state.selected);
        }

        if sync_editor {
            let text = selected_text_wide(app.workspace);
            SetWindowTextW(app.editor, text.as_ptr());
        }

        let label = app
            .state
            .selected_tab()
            .map(|tab| tab.label.as_str())
            .unwrap_or("Untitled");
        let title = format!("PlainPad - {label}");
        if app.rendered_title != title {
            let wide_title = wide(&title);
            SetWindowTextW(app.window, wide_title.as_ptr());
            app.rendered_title = title;
        }
    }
    app.syncing = false;
}

fn show_error(app: &mut App) {
    if let Some(error) = app.state.error.clone() {
        unsafe { pp_workspace_clear_error(app.workspace) };
        refresh(app, false);
        let message = wide(&error);
        let caption = wide("PlainPad");
        unsafe {
            MessageBoxW(
                app.window,
                message.as_ptr(),
                caption.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn apply_theme(app: &mut App) {
    let dark = app.theme.is_dark();
    let (background, foreground) = if dark {
        (rgb(32, 32, 32), rgb(235, 235, 235))
    } else {
        (rgb(255, 255, 255), rgb(20, 20, 20))
    };
    app.editor_background = background;
    app.editor_foreground = foreground;
    unsafe {
        if !app.editor_brush.is_null() {
            DeleteObject(app.editor_brush);
        }
        app.editor_brush = CreateSolidBrush(background);
        InvalidateRect(app.editor, ptr::null(), 1);
    }
}

fn system_prefers_dark() -> bool {
    let subkey = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value_name = wide("AppsUseLightTheme");
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    status == 0 && data == 0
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

fn open_dialog(owner: HWND) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 2048];
    let filter = wide("Text Files\0*.txt;*.md;*.text\0All Files\0*.*\0");
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
    let chosen = unsafe { GetOpenFileNameW(&mut dialog) };
    (chosen != 0).then(|| path_from_buffer(&buffer))
}

fn save_dialog(owner: HWND, suggested: &str) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 2048];
    let suggested = wide(suggested);
    let copy_len = suggested.len().saturating_sub(1).min(buffer.len() - 1);
    buffer[..copy_len].copy_from_slice(&suggested[..copy_len]);
    let filter = wide("Text Files\0*.txt\0All Files\0*.*\0");
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner;
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
    let chosen = unsafe { GetSaveFileNameW(&mut dialog) };
    (chosen != 0).then(|| path_from_buffer(&buffer))
}

fn path_from_buffer(buffer: &[u16]) -> PathBuf {
    let end = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    PathBuf::from(String::from_utf16_lossy(&buffer[..end]))
}

fn save(app: &mut App) -> bool {
    cancel_autosave(app);
    if app
        .state
        .selected_tab()
        .and_then(|tab| tab.path.as_ref())
        .is_some()
    {
        let saved = unsafe { pp_workspace_save_selected(app.workspace) };
        refresh(app, false);
        show_error(app);
        saved
    } else {
        save_as(app)
    }
}

fn save_as(app: &mut App) -> bool {
    cancel_autosave(app);
    let suggested = app
        .state
        .selected_tab()
        .and_then(|tab| tab.path.as_ref())
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled.txt".to_string());
    let Some(path) = save_dialog(app.window, &suggested) else {
        return false;
    };
    let saved = with_path(&path, |ptr, len| unsafe {
        pp_workspace_save_selected_as(app.workspace, ptr, len)
    });
    refresh(app, false);
    show_error(app);
    saved
}

fn open_file(app: &mut App) {
    if let Some(path) = open_dialog(app.window) {
        cancel_autosave(app);
        let opened = with_path(&path, |ptr, len| unsafe {
            pp_workspace_open(app.workspace, ptr, len)
        });
        refresh(app, opened);
        show_error(app);
    }
}

fn new_tab(app: &mut App) {
    cancel_autosave(app);
    let added = unsafe { pp_workspace_new_tab(app.workspace) };
    refresh(app, added);
    show_error(app);
}

/// Asks whether to keep a buffer's changes. Returns false when the caller
/// must not close the tab.
fn confirm_discard(app: &mut App) -> bool {
    let Some(tab) = app.state.selected_tab() else {
        return true;
    };
    let message = wide(&format!("Save changes to \"{}\"?", tab.title));
    let caption = wide("PlainPad");
    let answer = unsafe {
        MessageBoxW(
            app.window,
            message.as_ptr(),
            caption.as_ptr(),
            MB_YESNOCANCEL | MB_ICONWARNING,
        )
    };
    if answer == IDYES && !save(app) {
        return false;
    }
    answer == IDYES || answer == IDNO
}

fn close_tab(app: &mut App) {
    flush_autosave(app);
    let index = app.state.selected;
    if app
        .state
        .selected_tab()
        .map(|tab| tab.dirty)
        .unwrap_or(false)
        && !confirm_discard(app)
    {
        return;
    }
    unsafe { pp_workspace_close(app.workspace, index) };
    refresh(app, true);
}

fn select_tab(app: &mut App, index: usize) {
    if index == app.state.selected {
        return;
    }
    cancel_autosave(app);
    unsafe { pp_workspace_select(app.workspace, index) };
    refresh(app, true);
}

fn set_theme(app: &mut App, theme: Theme) {
    app.theme = theme;
    persist_theme(theme);
    apply_theme(app);
}

fn confirm_quit(app: &mut App) -> bool {
    flush_autosave(app);
    for index in 0..app.state.tabs.len() {
        if !app.state.tabs[index].dirty {
            continue;
        }
        unsafe { pp_workspace_select(app.workspace, index) };
        refresh(app, true);
        if !confirm_discard(app) {
            return false;
        }
    }
    true
}

fn handle_command(app: &mut App, id: usize) {
    match id {
        ID_NEW_TAB => new_tab(app),
        ID_OPEN => open_file(app),
        ID_SAVE => {
            save(app);
        }
        ID_SAVE_AS => {
            save_as(app);
        }
        ID_CLOSE_TAB => close_tab(app),
        ID_NEXT_TAB => {
            if app.state.tabs.len() > 1 {
                cancel_autosave(app);
                unsafe { pp_workspace_select_next(app.workspace) };
                refresh(app, true);
            }
        }
        ID_PREV_TAB => {
            if app.state.tabs.len() > 1 {
                cancel_autosave(app);
                unsafe { pp_workspace_select_previous(app.workspace) };
                refresh(app, true);
            }
        }
        ID_THEME_SYSTEM => set_theme(app, Theme::System),
        ID_THEME_LIGHT => set_theme(app, Theme::Light),
        ID_THEME_DARK => set_theme(app, Theme::Dark),
        ID_QUIT => unsafe {
            SendMessageW(app.window, WM_CLOSE, 0, 0);
        },
        id if id >= ID_TAB_FIRST => {
            let number = id - ID_TAB_FIRST + 1;
            if number >= 1 && number <= app.state.tabs.len() && number - 1 != app.state.selected {
                cancel_autosave(app);
                unsafe { pp_workspace_select_number(app.workspace, number) };
                refresh(app, true);
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COMMAND => {
            let id = (wparam & 0xffff) as usize;
            let notification = ((wparam >> 16) & 0xffff) as u32;
            if notification == EN_CHANGE {
                with_app(|app| {
                    if app.syncing || lparam as HWND != app.editor {
                        return;
                    }
                    let text = window_text(app.editor);
                    let chrome_changed = with_bytes(&text, |ptr, len| unsafe {
                        pp_workspace_edit_selected(app.workspace, ptr, len)
                    });
                    if chrome_changed {
                        refresh(app, false);
                    }
                    if app.state.autosave_pending {
                        schedule_autosave(app);
                    } else {
                        cancel_autosave(app);
                    }
                });
            } else {
                with_app(|app| handle_command(app, id));
            }
            0
        }
        WM_TIMER => {
            if wparam == AUTOSAVE_TIMER_ID {
                with_app(flush_autosave);
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xffff) as u32 == WA_INACTIVE {
                with_app(flush_autosave);
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_NOTIFY => {
            let header = &*(lparam as *const NMHDR);
            if header.code == TCN_SELCHANGE {
                with_app(|app| {
                    let index = SendMessageW(app.tab_control, TCM_GETCURSEL, 0, 0);
                    if index >= 0 {
                        select_tab(app, index as usize);
                    }
                });
            }
            0
        }
        WM_SIZE => {
            with_app(|app| {
                let mut rect = RECT::default();
                GetClientRect(hwnd, &mut rect);
                let width = rect.right - rect.left;
                let height = rect.bottom - rect.top;
                let tab_height = 28;
                MoveWindow(app.tab_control, 0, 0, width, tab_height, 1);
                MoveWindow(
                    app.editor,
                    0,
                    tab_height,
                    width,
                    (height - tab_height).max(0),
                    1,
                );
            });
            0
        }
        WM_CTLCOLOREDIT => {
            match with_app(|app| {
                let hdc = wparam as HDC;
                SetTextColor(hdc, app.editor_foreground);
                SetBkColor(hdc, app.editor_background);
                app.editor_brush
            }) {
                Some(brush) => brush as isize,
                None => 0,
            }
        }
        WM_CLOSE => {
            let quit = with_app(confirm_quit).unwrap_or(true);
            if quit {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, message, wparam, lparam),
    }
}

fn build_menu() -> HMENU {
    unsafe {
        let menu = CreateMenu();
        let file = CreateMenu();
        AppendMenuW(file, MF_STRING, ID_NEW_TAB, wide("New Tab\tCtrl+T").as_ptr());
        AppendMenuW(file, MF_STRING, ID_OPEN, wide("Open...\tCtrl+O").as_ptr());
        AppendMenuW(file, MF_STRING, ID_SAVE, wide("Save\tCtrl+S").as_ptr());
        AppendMenuW(
            file,
            MF_STRING,
            ID_SAVE_AS,
            wide("Save As...\tCtrl+Shift+S").as_ptr(),
        );
        AppendMenuW(
            file,
            MF_STRING,
            ID_CLOSE_TAB,
            wide("Close Tab\tCtrl+W").as_ptr(),
        );
        AppendMenuW(file, MF_STRING, ID_QUIT, wide("Quit\tAlt+F4").as_ptr());
        AppendMenuW(menu, MF_STRING, file as usize, wide("File").as_ptr());

        let tab_menu = CreateMenu();
        AppendMenuW(
            tab_menu,
            MF_STRING,
            ID_NEXT_TAB,
            wide("Next Tab\tCtrl+Tab").as_ptr(),
        );
        AppendMenuW(
            tab_menu,
            MF_STRING,
            ID_PREV_TAB,
            wide("Previous Tab\tCtrl+Shift+Tab").as_ptr(),
        );
        for number in 1..=10 {
            let label = if number == 10 {
                format!("Tab {number}\tCtrl+0")
            } else {
                format!("Tab {number}\tCtrl+{number}")
            };
            AppendMenuW(
                tab_menu,
                MF_STRING,
                ID_TAB_FIRST + number - 1,
                wide(&label).as_ptr(),
            );
        }
        AppendMenuW(menu, MF_STRING, tab_menu as usize, wide("Tab").as_ptr());

        let view = CreateMenu();
        let theme = CreateMenu();
        AppendMenuW(theme, MF_STRING, ID_THEME_SYSTEM, wide("System").as_ptr());
        AppendMenuW(theme, MF_STRING, ID_THEME_LIGHT, wide("Light").as_ptr());
        AppendMenuW(theme, MF_STRING, ID_THEME_DARK, wide("Dark").as_ptr());
        AppendMenuW(view, MF_STRING, theme as usize, wide("Theme").as_ptr());
        AppendMenuW(menu, MF_STRING, view as usize, wide("View").as_ptr());
        menu
    }
}

fn accelerator_table() -> HACCEL {
    let ctrl = (FCONTROL | FVIRTKEY) as u8;
    let ctrl_shift = (FCONTROL | FSHIFT | FVIRTKEY) as u8;
    let entries = [
        (ctrl, b'T' as u16, ID_NEW_TAB),
        (ctrl, b'O' as u16, ID_OPEN),
        (ctrl, b'S' as u16, ID_SAVE),
        (ctrl_shift, b'S' as u16, ID_SAVE_AS),
        (ctrl, b'W' as u16, ID_CLOSE_TAB),
        (ctrl, b'\t' as u16, ID_NEXT_TAB),
        (ctrl_shift, b'\t' as u16, ID_PREV_TAB),
        (ctrl, b'0' as u16, ID_TAB_FIRST + 9),
        (ctrl, b'1' as u16, ID_TAB_FIRST),
        (ctrl, b'2' as u16, ID_TAB_FIRST + 1),
        (ctrl, b'3' as u16, ID_TAB_FIRST + 2),
        (ctrl, b'4' as u16, ID_TAB_FIRST + 3),
        (ctrl, b'5' as u16, ID_TAB_FIRST + 4),
        (ctrl, b'6' as u16, ID_TAB_FIRST + 5),
        (ctrl, b'7' as u16, ID_TAB_FIRST + 6),
        (ctrl, b'8' as u16, ID_TAB_FIRST + 7),
        (ctrl, b'9' as u16, ID_TAB_FIRST + 8),
    ];
    let accelerators: Vec<ACCEL> = entries
        .iter()
        .map(|&(f_virt, key, command)| ACCEL {
            fVirt: f_virt,
            key,
            cmd: command as u16,
        })
        .collect();
    unsafe { CreateAcceleratorTableW(accelerators.as_ptr(), accelerators.len() as i32) }
}

fn main() {
    unsafe {
        let instance = GetModuleHandleW(ptr::null());
        let class_name = wide("PlainPadWindow");
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&class);

        let controls = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES,
        };
        InitCommonControlsEx(&controls);

        let menu = build_menu();
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name.as_ptr(),
            wide("PlainPad").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            900,
            640,
            ptr::null_mut(),
            menu,
            instance,
            ptr::null(),
        );
        if window.is_null() {
            return;
        }

        let tab_control = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            wide("SysTabControl32").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            0,
            0,
            0,
            0,
            window,
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        let editor = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            wide("EDIT").as_ptr(),
            wide("").as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_VSCROLL
                | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
            0,
            0,
            0,
            0,
            window,
            ptr::null_mut(),
            instance,
            ptr::null(),
        );
        SendMessageW(editor, EM_SETLIMITTEXT, 0, 0);

        let app = App {
            window,
            tab_control,
            editor,
            workspace: pp_workspace_create(),
            state: ShellState::unavailable(),
            rendered_labels: Vec::new(),
            rendered_selected: None,
            rendered_title: String::new(),
            theme: load_theme(),
            editor_brush: ptr::null_mut(),
            editor_background: rgb(255, 255, 255),
            editor_foreground: rgb(20, 20, 20),
            syncing: false,
        };
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        with_app(|app| {
            apply_theme(app);
            refresh(app, true);
        });

        ShowWindow(window, SW_SHOW);
        UpdateWindow(window);
        SetFocus(editor);

        let accelerators = accelerator_table();
        let mut message = MSG::default();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            if TranslateAcceleratorW(window, accelerators, &mut message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        if !accelerators.is_null() {
            DestroyAcceleratorTable(accelerators);
        }

        APP.with(|cell| {
            if let Some(app) = cell.borrow_mut().take() {
                pp_workspace_flush_autosave(app.workspace);
                pp_workspace_free(app.workspace);
                if !app.editor_brush.is_null() {
                    DeleteObject(app.editor_brush);
                }
            }
        });
    }
}
