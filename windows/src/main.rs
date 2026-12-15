#![windows_subsystem = "windows"]

//! Native Win32 shell for PlainPad. It talks to the shared Rust core through
//! the same C ABI as the SwiftUI shell (see src/ffi.rs in the core crate);
//! this file only wires that state to Windows controls.

use plainpad_core::default_note_dir;
use plainpad_core::ffi::{
    pp_free, pp_workspace_clear_error, pp_workspace_close, pp_workspace_create,
    pp_workspace_edit_selected, pp_workspace_free, pp_workspace_new_tab, pp_workspace_open,
    pp_workspace_save_selected, pp_workspace_save_selected_as, pp_workspace_select,
    pp_workspace_select_next, pp_workspace_select_number, pp_workspace_select_previous,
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
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW,
};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, NMHDR, TCIF_TEXT, TCITEMW, TCM_DELETEALLITEMS, TCM_GETCURSEL,
    TCM_INSERTITEMW, TCM_SETCURSEL, TCN_SELCHANGE, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateAcceleratorTableW, CreateMenu, CreateWindowExW, DefWindowProcW,
    DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, GetWindowTextLengthW,
    GetWindowTextW, LoadCursorW, MessageBoxW, MoveWindow, PostQuitMessage, RegisterClassW,
    SendMessageW, SetWindowTextW, ShowWindow, TranslateAcceleratorW, TranslateMessage, ACCEL,
    CW_USEDEFAULT, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, FCONTROL, FVIRTKEY, HACCEL, HMENU,
    IDC_ARROW, IDNO, IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_YESNOCANCEL, MF_STRING, MSG,
    SW_SHOW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_NOTIFY, WM_SIZE,
    WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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

const EN_CHANGE: u32 = 0x0300;
const EM_SETBKGNDCOLOR: u32 = 0x0444;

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

/// Decoded snapshot of the core state (see plainpad_core.h).
struct ShellState {
    tabs: Vec<TabView>,
    selected: usize,
    text: String,
    error: Option<String>,
}

impl ShellState {
    fn from_json(value: &Value) -> Self {
        Self {
            tabs: value["tabs"]
                .as_array()
                .map(|tabs| tabs.iter().map(TabView::from_json).collect())
                .unwrap_or_default(),
            selected: value["selected"].as_u64().unwrap_or(0) as usize,
            text: value["text"].as_str().unwrap_or("").to_string(),
            error: value["error"].as_str().map(str::to_owned),
        }
    }

    fn unavailable() -> Self {
        Self {
            tabs: Vec::new(),
            selected: 0,
            text: String::new(),
            error: Some("The document core is unavailable.".to_string()),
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

/// Redraws the chrome from the core state. The editor text is only
/// overwritten when `sync_editor` is set, so typing keeps its caret.
fn refresh(app: &mut App, sync_editor: bool) {
    app.state = read_state(app.workspace);
    app.syncing = true;
    unsafe {
        SendMessageW(app.tab_control, TCM_DELETEALLITEMS, 0, 0);
        for (index, tab) in app.state.tabs.iter().enumerate() {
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
            SendMessageW(
                app.tab_control,
                TCM_INSERTITEMW,
                index,
                &mut item as *mut TCITEMW as isize,
            );
        }
        SendMessageW(app.tab_control, TCM_SETCURSEL, app.state.selected, 0);

        if sync_editor {
            let text = wide(&app.state.text);
            SetWindowTextW(app.editor, text.as_ptr());
        }

        let label = app.state.selected_tab().map(|tab| tab.label.as_str()).unwrap_or("Untitled");
        let title = wide(&format!("PlainPad - {label}"));
        SetWindowTextW(app.window, title.as_ptr());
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
        SendMessageW(app.editor, EM_SETBKGNDCOLOR, 0, background as isize);
        InvalidateRect(app.editor, ptr::null(), 1);
    }
}

fn system_prefers_dark() -> bool {
    use std::process::Command;
    let output = Command::new("reg")
        .args([
            "query",
            "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
            "/v",
            "AppsUseLightTheme",
        ])
        .output();
    match output {
        Ok(output) => String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .last()
            .map(|value| value == "0x0")
            .unwrap_or(false),
        Err(_) => false,
    }
}

fn theme_path() -> Option<PathBuf> {
    default_note_dir().map(|dir| dir.join("theme.txt"))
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
    buffer[..suggested.len() - 1].copy_from_slice(&suggested[..suggested.len() - 1]);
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
    if app.state.selected_tab().and_then(|tab| tab.path.as_ref()).is_some() {
        let saved = unsafe { pp_workspace_save_selected(app.workspace) };
        refresh(app, false);
        show_error(app);
        saved
    } else {
        save_as(app)
    }
}

fn save_as(app: &mut App) -> bool {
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
        with_path(&path, |ptr, len| unsafe {
            pp_workspace_open(app.workspace, ptr, len)
        });
        refresh(app, true);
        show_error(app);
    }
}

fn new_tab(app: &mut App) {
    unsafe { pp_workspace_new_tab(app.workspace) };
    refresh(app, true);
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
    let index = app.state.selected;
    if app.state.selected_tab().map(|tab| tab.dirty).unwrap_or(false) && !confirm_discard(app) {
        return;
    }
    unsafe { pp_workspace_close(app.workspace, index) };
    refresh(app, true);
}

fn select_tab(app: &mut App, index: usize) {
    unsafe { pp_workspace_select(app.workspace, index) };
    refresh(app, true);
}

fn set_theme(app: &mut App, theme: Theme) {
    app.theme = theme;
    persist_theme(theme);
    apply_theme(app);
}

fn confirm_quit(app: &mut App) -> bool {
    for index in 0..app.state.tabs.len() {
        if !app.state.tabs[index].dirty {
            continue;
        }
        unsafe { pp_workspace_select(app.workspace, index) };
        refresh(app, false);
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
            unsafe { pp_workspace_select_next(app.workspace) };
            refresh(app, true);
        }
        ID_PREV_TAB => {
            unsafe { pp_workspace_select_previous(app.workspace) };
            refresh(app, true);
        }
        ID_THEME_SYSTEM => set_theme(app, Theme::System),
        ID_THEME_LIGHT => set_theme(app, Theme::Light),
        ID_THEME_DARK => set_theme(app, Theme::Dark),
        ID_QUIT => unsafe {
            DestroyWindow(app.window);
        },
        id if id >= ID_TAB_FIRST => {
            let number = id - ID_TAB_FIRST + 1;
            unsafe { pp_workspace_select_number(app.workspace, number) };
            refresh(app, true);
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
                    if app.syncing {
                        return;
                    }
                    let text = window_text(app.editor);
                    with_bytes(&text, |ptr, len| unsafe {
                        pp_workspace_edit_selected(app.workspace, ptr, len)
                    });
                    // Autosave failures stay visible as the tab's dirty marker.
                    unsafe { pp_workspace_clear_error(app.workspace) };
                    refresh(app, false);
                });
            } else {
                with_app(|app| handle_command(app, id));
            }
            0
        }
        WM_NOTIFY => {
            let header = &*(lparam as *const NMHDR);
            if header.code == TCN_SELCHANGE {
                with_app(|app| {
                    let index = SendMessageW(app.tab_control, TCM_GETCURSEL, 0, 0);
                    select_tab(app, index as usize);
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
                MoveWindow(app.editor, 0, tab_height, width, (height - tab_height).max(0), 1);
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
        AppendMenuW(file, MF_STRING, ID_SAVE_AS, wide("Save As...\tCtrl+Shift+S").as_ptr());
        AppendMenuW(file, MF_STRING, ID_CLOSE_TAB, wide("Close Tab\tCtrl+W").as_ptr());
        AppendMenuW(file, MF_STRING, ID_QUIT, wide("Quit\tAlt+F4").as_ptr());
        AppendMenuW(menu, MF_STRING, file as usize, wide("File").as_ptr());

        let tab_menu = CreateMenu();
        AppendMenuW(tab_menu, MF_STRING, ID_NEXT_TAB, wide("Next Tab\tCtrl+Tab").as_ptr());
        AppendMenuW(tab_menu, MF_STRING, ID_PREV_TAB, wide("Previous Tab\tCtrl+Shift+Tab").as_ptr());
        for number in 1..=10 {
            let label = if number == 10 {
                format!("Tab {number}\tCtrl+0")
            } else {
                format!("Tab {number}\tCtrl+{number}")
            };
            AppendMenuW(tab_menu, MF_STRING, ID_TAB_FIRST + number - 1, wide(&label).as_ptr());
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
    let entries = [
        (b'T' as u16, ID_NEW_TAB),
        (b'O' as u16, ID_OPEN),
        (b'S' as u16, ID_SAVE),
        (b'W' as u16, ID_CLOSE_TAB),
        (b'\t' as u16, ID_NEXT_TAB),
        (b'0' as u16, ID_TAB_FIRST + 9),
        (b'1' as u16, ID_TAB_FIRST),
        (b'2' as u16, ID_TAB_FIRST + 1),
        (b'3' as u16, ID_TAB_FIRST + 2),
        (b'4' as u16, ID_TAB_FIRST + 3),
        (b'5' as u16, ID_TAB_FIRST + 4),
        (b'6' as u16, ID_TAB_FIRST + 5),
        (b'7' as u16, ID_TAB_FIRST + 6),
        (b'8' as u16, ID_TAB_FIRST + 7),
        (b'9' as u16, ID_TAB_FIRST + 8),
    ];
    let accelerators: Vec<ACCEL> = entries
        .iter()
        .map(|&(key, command)| ACCEL {
            fVirt: (FCONTROL | FVIRTKEY) as u8,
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

        let app = App {
            window,
            tab_control,
            editor,
            workspace: pp_workspace_create(),
            state: ShellState::unavailable(),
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

        APP.with(|cell| {
            if let Some(app) = cell.borrow_mut().take() {
                pp_workspace_free(app.workspace);
                if !app.editor_brush.is_null() {
                    DeleteObject(app.editor_brush);
                }
            }
        });
    }
}
