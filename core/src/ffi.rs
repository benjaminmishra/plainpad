//! C ABI surface consumed by the SwiftUI shell.
//!
//! The matching declarations live in
//! `shells/macos/Sources/CPlainPadCore/include/plainpad_core.h`; keep the two in sync
//! (the header is the contract the Swift side compiles against).

use crate::document::{Workspace, MAX_TABS};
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

/// Snapshot the UI needs after every operation. Keep in sync with the
/// `WorkspaceState` decoder in app/Sources/PlainPadKit/Workspace.swift.
fn state_json(workspace: &Workspace) -> String {
    let tabs: Vec<_> = workspace
        .tabs()
        .iter()
        .map(|tab| {
            serde_json::json!({
                "id": tab.id,
                "title": tab.display_name(),
                "label": tab.label(),
                "dirty": tab.has_unsaved_changes(),
                "path": tab.url.as_ref().map(|url| url.to_string_lossy()),
            })
        })
        .collect();
    serde_json::json!({
        "tabs": tabs,
        "selected": workspace.selected_index(),
        "text": workspace.selected().text,
        "error": workspace.error(),
        "can_add_tab": workspace.can_add_tab(),
        "max_tabs": MAX_TABS,
    })
    .to_string()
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

/// # Safety
/// `workspace` must be a live pointer from [`pp_workspace_create`].
#[no_mangle]
pub unsafe extern "C" fn pp_workspace_state(workspace: *const PpWorkspace) -> PpBuffer {
    match workspace.as_ref() {
        Some(workspace) => PpBuffer::from_vec(state_json(&workspace.inner).into_bytes()),
        None => PpBuffer::failed(),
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
    fn state_json_describes_tabs_and_selection() {
        let workspace = Workspace::with_default_note(None);
        let state: serde_json::Value =
            serde_json::from_str(&state_json(&workspace)).expect("valid json");
        assert_eq!(state["tabs"][0]["title"], "Untitled");
        assert_eq!(state["tabs"][0]["label"], "Untitled");
        assert_eq!(state["tabs"][0]["dirty"], false);
        assert!(state["tabs"][0]["path"].is_null());
        assert_eq!(state["selected"], 0);
        assert_eq!(state["text"], "");
        assert!(state["error"].is_null());
        assert_eq!(state["can_add_tab"], true);
        assert_eq!(state["max_tabs"], MAX_TABS);
    }
}
