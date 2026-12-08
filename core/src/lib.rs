//! C ABI surface consumed by the SwiftUI app.
//!
//! The matching declarations live in `include/plainpad_core.h`; keep the two
//! in sync (the header is the contract the Swift side compiles against).

mod note;

use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::slice;

#[repr(C)]
pub struct PpBuffer {
    ptr: *mut u8,
    len: usize,
    ok: bool,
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
/// See [`bytes_from_raw`].
unsafe fn path_from_raw<'a>(ptr: *const u8, len: usize) -> &'a Path {
    Path::new(std::ffi::OsStr::from_bytes(bytes_from_raw(ptr, len)))
}

#[no_mangle]
pub extern "C" fn pp_default_note_path() -> PpBuffer {
    match note::default_note_path() {
        Ok(path) => PpBuffer::from_vec(path.to_string_lossy().into_owned().into_bytes()),
        Err(_) => PpBuffer::failed(),
    }
}

/// # Safety
/// See [`bytes_from_raw`].
#[no_mangle]
pub unsafe extern "C" fn pp_load_note(path_ptr: *const u8, path_len: usize) -> PpBuffer {
    match note::load(path_from_raw(path_ptr, path_len)) {
        Ok(bytes) => PpBuffer::from_vec(bytes),
        Err(_) => PpBuffer::failed(),
    }
}

/// # Safety
/// See [`bytes_from_raw`].
#[no_mangle]
pub unsafe extern "C" fn pp_save_note(
    path_ptr: *const u8,
    path_len: usize,
    text_ptr: *const u8,
    text_len: usize,
) -> bool {
    let path = path_from_raw(path_ptr, path_len);
    let text = bytes_from_raw(text_ptr, text_len);
    note::save(path, text).is_ok()
}

#[no_mangle]
pub extern "C" fn pp_reset_default_note() -> bool {
    note::reset_default_note().is_ok()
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
