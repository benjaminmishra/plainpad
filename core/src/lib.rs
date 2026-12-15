//! Shared PlainPad core: the document model and note storage used by every
//! UI shell.
//!
//! The C ABI in `ffi` is compiled for shells that are not written in Rust
//! (the SwiftUI app). Rust shells depend on this crate directly.

pub mod document;
mod note;

pub use note::default_note_dir;

#[cfg(feature = "ffi")]
pub mod ffi;
