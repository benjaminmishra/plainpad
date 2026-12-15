# Changelog

## v0.4.0 - Linux support

### What's New
- **Linux shell**: native 64-bit GTK 4 app (`shells/linux/`, Rust + `gtk4-rs`) supporting Wayland and X11 with tabs, native menus, keyboard shortcuts, open/save dialogs, light/dark/system themes, debounced autosave, and unsaved-change quit prompts.
- **Unified C ABI across all three platforms**: macOS (SwiftUI), Windows (Win32), and Linux (GTK 4) all call the same `plainpad_core::ffi` ABI and decode the same chrome JSON snapshot.
- **Linux release pipeline**: tagged releases now test and package `PlainPad-v0.4.0-linux-x86_64.tar.gz` alongside macOS universal and Windows `x86_64` builds.

### Installation

**macOS (Universal — Apple Silicon & Intel):**
Download `PlainPad-v0.4.0-macos-universal.zip` from the releases page, or install with Homebrew:

```sh
brew tap benjaminmishra/plainpad https://github.com/benjaminmishra/plainpad.git
brew install --cask plainpad
```

**Windows (64-bit):**
Download `PlainPad-v0.4.0-windows-x86_64.zip` from the releases page, extract `PlainPad.exe`, and run it.

**Linux (64-bit, GTK 4):**
Download `PlainPad-v0.4.0-linux-x86_64.tar.gz`, extract with `tar -xzf PlainPad-v0.4.0-linux-x86_64.tar.gz`, and run `./PlainPad` (requires GTK 4, e.g. `libgtk-4-1`).

## v0.3.0 - Windows & Performance

### What's New
- **Windows support**: PlainPad now ships a native Win32 app (`shells/windows/`, Rust + `windows-sys`) with tabs, menus, keyboard shortcuts, open/save dialogs, autosave, light/dark/system themes, and unsaved-change prompts.
- **Shared Rust core**: tabs, selection, autosave, limits, and errors live once in `core/src/document.rs`, shared by both the macOS SwiftUI shell and the Windows Win32 shell through a single C ABI (`core/src/ffi.rs`).
- **Faster, zero-jank typing**: debounced atomic autosave removes blocking disk `fsync` from keystrokes, flushing automatically after a short pause, on tab switch, on app blur, and on close/quit.
- **Leaner FFI & UI updates**: document text is no longer round-tripped through JSON on every keystroke (`pp_workspace_selected_text` zero-copy slice), SwiftUI isolates the editor from chrome re-renders, Win32 updates tabs differentially, and Windows theme detection reads the registry directly without spawning a subprocess.
- **Bug fixes & polish**: closing an earlier tab keeps the active tab selected, closing a clean background tab no longer hijacks focus, `Ctrl+Shift+S` / `Ctrl+Shift+Tab` accelerators work on Windows, and `File > Quit` on Windows prompts before discarding unsaved tabs.
- **Platform config dirs**: notes live in `~/Library/Application Support/PlainPad` on macOS, `%APPDATA%\PlainPad` on Windows, and `$XDG_CONFIG_HOME/PlainPad` elsewhere.

### Installation

**macOS (Universal — Apple Silicon & Intel):**
Download `PlainPad-v0.3.0-macos-universal.zip` from the releases page, or install with Homebrew:

```sh
brew tap benjaminmishra/plainpad https://github.com/benjaminmishra/plainpad.git
brew install --cask plainpad
```

The macOS app is ad-hoc signed and not notarized. On first launch, right-click the app and choose **Open**, or run `xattr -cr /Applications/PlainPad.app`.

**Windows (64-bit):**
Download `PlainPad-v0.3.0-windows-x86_64.zip` from the releases page, extract `PlainPad.exe`, and run it. Because the binary is unsigned, Windows SmartScreen may ask you to click **More info → Run anyway** on first launch.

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
