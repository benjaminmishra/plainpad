# Changelog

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
