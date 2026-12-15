//! C ABI surface consumed by every platform shell.
//!
//! The matching declarations live in
//! `shells/macos/Sources/CPlainPadCore/include/plainpad_core.h`; keep the two in sync
//! (the header is the contract the Swift side compiles against).

use crate::document::{Workspace, AUTOSAVE_DELAY_MS, MAX_TABS};
use crate::note;
use std::io::Write;
use std::path::PathBuf;
use std::ptr;
use std::slice;

#[repr(C)]
pub struct PpBuffer {
    pub ptr: *mut u8,
    pub len: usize,
    pub ok: bool,
}

impl PpBuffer {
    fn failed() -> Self {
        Self {
            ptr: ptr::null_mut(),
            len: 0,
            ok: false,
        }
    }

    fn from_vec(bytes: Vec<u8>) -> Self {
        let boxed = bytes.into_boxed_slice();
        let len = boxed.len();
        let ptr = Box::into_raw(boxed) as *mut u8;
        Self { ptr, len, ok: true }
    }
}

#[repr(C)]
pub struct PpSlice {
    pub ptr: *const u8,
    pub len: usize,
    pub ok: bool,
}

impl PpSlice {
    fn failed() -> Self {
        Self {
            ptr: ptr::null(),
            len: 0,
            ok: false,
        }
    }

    fn from_str(text: &str) -> Self {
        Self {
            ptr: text.as_ptr(),
            len: text.len(),
            ok: true,
        }
    }
}

pub struct PpWorkspace {
    inner: Workspace,
}

/// # Safety
/// `ptr` must point to `len` readable bytes, or `len` must be 0.
unsafe fn bytes_from_raw<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 {
        &[]
    } else {
        slice::from_raw_parts(ptr, len)
    }
}

/// # Safety
/// See [`bytes_from_raw`]. The bytes are UTF-8 on Windows and raw OS bytes on
/// Unix, matching how each shell encodes paths.
unsafe fn path_from_raw(ptr: *const u8, len: usize) -> PathBuf {
    let bytes = bytes_from_raw(ptr, len);
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

fn path_to_bytes(path: &std::path::Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned().into_bytes()
    }
}

fn write_json_str(out: &mut Vec<u8>, value: &str) {
    serde_json::to_writer(&mut *out, value).expect("writing JSON string to Vec cannot fail");
}

fn write_json_opt_str(out: &mut Vec<u8>, value: Option<&str>) {
    match value {
        Some(text) => write_json_str(out, text),
        None => out.extend_from_slice(b"null"),
    }
}

/// Compact JSON snapshot of workspace chrome (excluding buffer body text).
/// Keep in sync with `WorkspaceState` in `shells/macos/Sources/PlainPadKit/Workspace.swift`
/// and `ShellState` in `shells/windows/src/main.rs`.
fn state_json_bytes(workspace: &Workspace) -> Vec<u8> {
    let tabs = workspace.tabs();
    let mut out = Vec::with_capacity(160 + tabs.len() * 128);
    out.extend_from_slice(b"{\"tabs\":[");
    for (index, tab) in tabs.iter().enumerate() {
        if index > 0 {
            out.push(b',');
        }
        let title = tab.display_name();
        let dirty = tab.has_unsaved_changes();
        let _ = write!(out, "{{\"id\":{},\"title\":", tab.id);
        write_json_str(&mut out, &title);
        out.extend_from_slice(b",\"label\":");
        if dirty {
            let label = tab.label();
            write_json_str(&mut out, &label);
        } else {
            write_json_str(&mut out, &title);
        }
        let _ = write!(out, ",\"dirty\":{dirty},\"path\":");
        let path = tab.url.as_ref().map(|url| url.to_string_lossy());
        write_json_opt_str(&mut out, path.as_deref());
        out.push(b'}');
    }
    let _ = write!(out, "],\"selected\":{},\"error\":", workspace.selected_index());
    write_json_opt_str(&mut out, workspace.error());
    let _ = write!(
        out,
        ",\"can_add_tab\":{},\"max_tabs\":{MAX_TABS},\"autosave_delay_ms\":{AUTOSAVE_DELAY_MS},\"autosave_pending\":{}}}",
        workspace.can_add_tab(),
        workspace.has_pending_autosave()
    );
    out
}

#[no_mangle]
pub extern "C" fn pp_workspace_create() -> *mut PpWorkspace {
    Box::into_raw(Box::new(PpWorkspace {
        inner: Workspace::new(),
    }))
}

/// # Safety
/// `workspace` must come from [`pp_workspace_create`] and not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_free(workspace: *mut PpWorkspace) {
    if !workspace.is_null() {
        drop(Box::from_raw(workspace));
    }
}

#[no_mangle]
pub extern "C" fn pp_config_dir() -> PpBuffer {
    match note::default_note_dir() {
        Some(dir) => PpBuffer::from_vec(path_to_bytes(&dir)),
        None => PpBuffer::failed(),
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_state(workspace: *const PpWorkspace) -> PpBuffer {
    match workspace.as_ref() {
        Some(workspace) => PpBuffer::from_vec(state_json_bytes(&workspace.inner)),
        None => PpBuffer::failed(),
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`]. The returned
/// slice borrows directly from `workspace` and is invalidated by the next
/// mutating call on `workspace`.
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_selected_text(workspace: *const PpWorkspace) -> PpSlice {
    match workspace.as_ref() {
        Some(workspace) => PpSlice::from_str(&workspace.inner.selected().text),
        None => PpSlice::failed(),
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_new_tab(workspace: *mut PpWorkspace) -> bool {
    match workspace.as_mut() {
        Some(workspace) => workspace.inner.new_tab(),
        None => false,
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`]; see
/// [`bytes_from_raw`] for the path.
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_open(
    workspace: *mut PpWorkspace,
    path_ptr: *const u8,
    path_len: usize,
) -> bool {
    let Some(workspace) = workspace.as_mut() else {
        return false;
    };
    workspace.inner.open(&path_from_raw(path_ptr, path_len))
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_close(workspace: *mut PpWorkspace, index: usize) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.close(index);
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_select(workspace: *mut PpWorkspace, index: usize) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.select(index);
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_select_number(workspace: *mut PpWorkspace, number: usize) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.select_number(number);
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_select_next(workspace: *mut PpWorkspace) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.select_next();
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_select_previous(workspace: *mut PpWorkspace) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.select_previous();
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`]; see
/// [`bytes_from_raw`] for the text.
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_edit_selected(
    workspace: *mut PpWorkspace,
    text_ptr: *const u8,
    text_len: usize,
) -> bool {
    let Some(workspace) = workspace.as_mut() else {
        return false;
    };
    let text = String::from_utf8_lossy(bytes_from_raw(text_ptr, text_len));
    workspace.inner.edit_selected(&text)
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_flush_autosave(workspace: *mut PpWorkspace) -> bool {
    match workspace.as_mut() {
        Some(workspace) => workspace.inner.flush_autosave(),
        None => false,
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_save_selected(workspace: *mut PpWorkspace) -> bool {
    match workspace.as_mut() {
        Some(workspace) => workspace.inner.save_selected(),
        None => false,
    }
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`]; see
/// [`bytes_from_raw`] for the path.
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_save_selected_as(
    workspace: *mut PpWorkspace,
    path_ptr: *const u8,
    path_len: usize,
) -> bool {
    let Some(workspace) = workspace.as_mut() else {
        return false;
    };
    workspace
        .inner
        .save_selected_as(&path_from_raw(path_ptr, path_len))
}

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_clear_error(workspace: *mut PpWorkspace) {
    if let Some(workspace) = workspace.as_mut() {
        workspace.inner.clear_error();
    }
}

/// # Safety
/// `ptr` must come from a `PpBuffer` with `ok == true` and the same `len`,
/// and must not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn pp_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() {
        return;
    }
    drop(Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_json_describes_tabs_and_chrome_without_text() {
        let workspace = Workspace::with_default_note(None);
        let bytes = state_json_bytes(&workspace);
        let state: serde_json::Value = serde_json::from_slice(&bytes).expect("valid json");
        assert_eq!(state["tabs"][0]["title"], "Untitled");
        assert_eq!(state["tabs"][0]["label"], "Untitled");
        assert_eq!(state["tabs"][0]["dirty"], false);
        assert!(state["tabs"][0]["path"].is_null());
        assert_eq!(state["selected"], 0);
        assert!(state.get("text").is_none());
        assert!(state["error"].is_null());
        assert_eq!(state["can_add_tab"], true);
        assert_eq!(state["max_tabs"], MAX_TABS);
        assert_eq!(state["autosave_delay_ms"], AUTOSAVE_DELAY_MS);
        assert_eq!(state["autosave_pending"], false);
    }

    #[test]
    fn selected_text_slice_returns_zero_copy_utf8() {
        let mut handle = Box::new(PpWorkspace {
            inner: Workspace::with_default_note(None),
        });
        let sample = "hello\n\"world\" 🌍";
        let changed = unsafe {
            pp_workspace_edit_selected(&mut *handle, sample.as_ptr(), sample.len())
        };
        assert!(changed);
        // Second edit on an already-dirty untitled tab does not change chrome.
        let sample2 = "hello\n\"world\" 🌍!";
        let changed2 = unsafe {
            pp_workspace_edit_selected(&mut *handle, sample2.as_ptr(), sample2.len())
        };
        assert!(!changed2);

        let slice = unsafe { pp_workspace_selected_text(&*handle) };
        assert!(slice.ok);
        let read = unsafe { std::str::from_utf8(slice::from_raw_parts(slice.ptr, slice.len)) };
        assert_eq!(read.unwrap(), sample2);
    }

    #[test]
    fn config_dir_round_trips_through_buffer() {
        let buffer = pp_config_dir();
        if buffer.ok {
            assert!(buffer.len > 0);
            unsafe { pp_free(buffer.ptr, buffer.len) };
        }
    }
}
