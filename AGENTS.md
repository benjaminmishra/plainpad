# PlainPad Agent Guide

## Purpose

This repository builds and packages `PlainPad`, a minimal plaintext note app:
a shared Rust core in `core/`, a SwiftUI shell in `shells/macos/` (macOS), a Win32
shell in `shells/windows/` (Windows), and a GTK 4 shell in `shells/linux/` (Linux).

## Preferred Interface

Use the root Makefile:

```bash
make bundle
```

Do not guess build commands when the Makefile already exposes them.

## Stable Commands

- `make bundle`
- `make run`
- `make open-app`
- `make test`
- `make test-core`
- `make test-app`
- `make windows`
- `make linux`
- `make package`
- `make package UNIVERSAL=1`
- `make paths`
- `make doctor`
- `make clean`

## Output Contract

- Build artifacts are written under `dist/`.
- `make package` writes a ZIP and a matching `.sha256` file to `dist/`.
- `VERSION` is the single source of truth for the release version.
- Swift tests need Xcode's XCTest; the Makefile selects Xcode automatically
  when `/Applications/Xcode.app` exists.
- `make windows`
- `make linux` only compile-checks the Win32 shell; linking an `.exe` needs a
  Windows host or toolchain.

## Important Paths

- App bundle: `dist/PlainPad.app`
- ZIP package: `dist/PlainPad-v<VERSION>-macos-<ARCH>.zip`
- Homebrew cask: `Casks/plainpad.rb`
- Release workflow: `.github/workflows/release.yml` (runs on `v*` tags)
- Default note file (macOS): `~/Library/Application Support/PlainPad/default-note.txt`
- Default note file (Windows): `%APPDATA%\PlainPad\default-note.txt`
- Default note file (Linux): `$XDG_CONFIG_HOME/PlainPad/default-note.txt` (or `~/.config/PlainPad/default-note.txt`)

## Architecture Rules

- `core/src/note.rs` is the only place that knows note paths and file I/O.
- `core/src/document.rs` owns tabs, selection, autosave, limits and errors.
  Shells must not reimplement that logic.
- The C ABI is declared in `shells/macos/Sources/CPlainPadCore/include/plainpad_core.h`;
  `core/src/ffi.rs` implements it. Change both together.
- Both shells use that same C ABI (`ffi` feature, on by default) and decode the
  same JSON state; do not add a second access path to the core.
- Add tests for behavior changes: `core/src/note.rs` and
  `core/src/document.rs` for core behavior, `shells/macos/Tests/PlainPadTests/` for the
  Swift shell.
