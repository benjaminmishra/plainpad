# Changelog

## Unreleased

### What's New
- **Shared Rust core**: tabs, selection, autosave, limits and errors moved from Swift into `core/src/document.rs`, with the full test suite ported to Rust. The macOS app is now a thin SwiftUI shell over the core.
- **Windows shell**: a native Win32 app in `shells/windows/` (Rust + `windows-sys`) using the same core: tabs, editor, menus, open/save dialogs, autosave, themes and quit prompts. Compile-checked with `make windows`.
- **One shell interface**: both shells call the same C ABI and decode the same JSON state; dirty-marker labels are formatted by the core.
- **Platform config dirs**: notes live under the platform's config directory (`~/Library/Application Support` on macOS, `%APPDATA%` on Windows, `$XDG_CONFIG_HOME` elsewhere).

## v0.2.0 - Tabs

### What's New
- **Tabs**: up to 10 tabs open at once, each an independent text buffer with its own file and autosave. Open files land in new tabs, closing the last tab opens a fresh buffer.
- **Keyboard shortcuts**: Cmd+T new tab, Cmd+W close tab, Cmd+] / Cmd+[ next / previous tab, Cmd+1–9 select a tab.
- **Plain-text open panel**: `.txt` and other plain-text files can be opened from the app.

### Installation
Download `PlainPad-v0.2.0-macos-universal.zip` from the releases page, or:

```sh
brew tap benjaminmishra/plainpad https://github.com/benjaminmishra/plainpad.git
brew install --cask plainpad
```

The app is ad-hoc signed and not notarized. On first launch, right-click the app and choose **Open**.

## v0.1.0 - SwiftUI + Rust rewrite

### What's New
- **SwiftUI interface**: the editor is now a native SwiftUI app (`app/`), replacing the Objective-C/AppKit implementation.
- **Rust core**: note persistence moved to a Rust library (`core/`) with a small C ABI (`plainpad_core.h`), tested with `cargo test`.
- **Autosave**: edits are written to the current note as you type.
- **Themes**: System, Light and Dark from View > Theme (Cmd+0/1/2), remembered across launches.
- **Open/Save**: New, Open, Save and Save As from the File menu, plus opening files from Finder or the command line.
- **Makefile workflow**: `make bundle`, `make run`, `make test`, `make package` replace the old `./plainpad` CLI.

### Installation
Download `PlainPad-v0.1.0-macos-x86_64.zip` from the releases page, or:

```sh
brew install --cask benjaminmishra/plainpad/plainpad
```

The app is ad-hoc signed and not notarized. On first launch, right-click the app and choose **Open**.
