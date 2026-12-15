# PlainPad Agent Guide

## Purpose

This repository builds and packages `PlainPad`, a minimal macOS plaintext note
app: SwiftUI interface in `app/`, Rust note storage in `core/`.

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

## Important Paths

- App bundle: `dist/PlainPad.app`
- ZIP package: `dist/PlainPad-v<VERSION>-macos-<ARCH>.zip`
- Homebrew cask: `Casks/plainpad.rb`
- Release workflow: `.github/workflows/release.yml` (runs on `v*` tags)
- Default note file: `~/Library/Application Support/PlainPad/default-note.txt`

## Architecture Rules

- `core/src/note.rs` is the only place that knows note paths and file I/O.
- The C ABI is declared in `app/Sources/CPlainPadCore/include/plainpad_core.h`;
  `core/src/lib.rs` implements it. Change both together.
- Swift code talks to the core through `NoteStorage`; `NoteTab` must not
  import the C module directly.
- `Workspace` owns the tab list (at most `Workspace.maxTabs`), selection and
  theme; `NoteTab` is one buffer backed by one file.
- Add tests for behavior changes: `core/src/note.rs` for storage,
  `app/Tests/PlainPadTests/` for the document model.
