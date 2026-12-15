//! Shared PlainPad core: the document model and note storage used by every
//! UI shell.
//!
//! Every platform shell accesses this crate through the C ABI in `ffi`.

pub mod document;
mod note;

#[cfg(feature = "ffi")]
pub mod ffi;
