# PlainPad

A minimal plaintext notes app with a shared **Rust** core and native shells per platform: **SwiftUI** on macOS, **Win32** on Windows, and **GTK 4** on Linux.

It is intentionally narrow in scope:

- Plain text only
- Native window and menus on each platform
- Autosave for the current note
- Light, Dark, and System theme support
- Local packaging into a `.app` bundle and ZIP archive on macOS

## Features

- Up to 10 tabs at a time, each an independent text buffer
- Native editor with `New Tab`, `Open`, `Save`, and `Save As...`
- Autosaves each tab back to its file
- Opens `.txt` and other plain-text files from the app, Finder, or the command line
- Theme switching through `View > Theme > System|Light|Dark`
- Build output as both a raw binary and a proper macOS `.app`

## Requirements

- macOS 12 or newer for the macOS app
- Windows 10 or newer for the Windows shell
- Linux with GTK 4 (`libgtk-4-dev` to build, `libgtk-4-1` to run) for the Linux shell
- Swift 5.7+ (Xcode or Command Line Tools; XCTest needs Xcode)
- Rust 1.70+ (`cargo`)

## Quick Start

From the repository root:

```bash
make bundle
make open-app
```

## Commands

| Command | What it does |
| --- | --- |
| `make bundle` | Build the Rust core, the Swift app, and `dist/PlainPad.app` |
| `make run` | Build and run the app binary |
| `make open-app` | Build and open the app bundle |
| `make test` | Run the Rust and Swift test suites |
| `make test-core` | Run only the Rust tests |
| `make test-app` | Run only the Swift tests |
| `make windows` | Compile-check the Win32 shell for Windows |
| `make linux` | Build the GTK 4 shell for Linux |
| `make package` | Build and zip the app into `dist/` with a SHA-256 checksum |
| `make paths` | Print build artifact locations |
| `make doctor` | Print local toolchain status |
| `make clean` | Remove build artifacts |

## Project Layout

- `core/`: Rust core shared by every shell
  - `src/document.rs`: tabs, selection, autosave, errors
  - `src/note.rs`: note paths and file I/O
  - `src/ffi.rs`: C ABI used by the shells (feature `ffi`, on by default)
- `shells/`: one directory per platform UI
  - `macos/`: SwiftUI shell and Swift package
    - `Sources/PlainPadApp/`: app entry point, views, menus, AppKit delegate
    - `Sources/PlainPadKit/`: FFI wrapper, theme
    - `Sources/CPlainPadCore/`: C module exposing the Rust ABI to Swift
    - `Tests/PlainPadTests/`: Swift unit tests
  - `windows/`: Win32 shell in Rust
  - `linux/`: GTK 4 shell in Rust
- `assets/PlainPad.icns`: app icon
- `docs/`: one-page website (deployed to Cloudflare)
- `Casks/plainpad.rb`: Homebrew cask (tap hosted in this repo)
- `.github/workflows/release.yml`: tag-triggered release build
- `VERSION`: release version, single source of truth
- `CHANGELOG.md`: release notes

## Architecture

Every behavior lives once, in the Rust core:

- `core/src/note.rs` owns where notes live (per-platform config directory)
  and how they are read and written (atomic writes, strict UTF-8).
- `core/src/document.rs` owns tabs, selection, autosave, the 10-tab limit and
  error reporting.
- Shells are thin and use one interface. The macOS (`shells/macos/`), Windows
  (`shells/windows/`), and Linux (`shells/linux/`) shells all call the C ABI in
  `core/src/ffi.rs` (declared in `shells/macos/Sources/CPlainPadCore/include/plainpad_core.h`)
  and decode the same JSON state snapshot.

## Testing

```bash
make test
```

Rust tests cover storage and the document model (`cargo test` in `core/`).
Swift tests cover theme behavior and decoding of the core state snapshot
(`swift test` in `shells/macos/`). The Win32 shell is compile-checked with
`make windows`.

## Packaging and Release

Releases are published by `.github/workflows/release.yml`: push a `v*` tag and
the workflow runs tests on macOS, Windows, and Linux, builds a universal macOS
`.app`, a 64-bit Windows `.exe`, and a 64-bit Linux GTK 4 binary, and attaches
`PlainPad-v<VERSION>-macos-universal.zip`, `PlainPad-v<VERSION>-windows-x86_64.zip`,
and `PlainPad-v<VERSION>-linux-x86_64.tar.gz` (with `.sha256` checksums) to a
GitHub release.

```bash
git tag -a v0.4.0 -m "PlainPad v0.4.0"
git push origin v0.4.0
```

To package locally instead:

```bash
make package        # native architecture
make package UNIVERSAL=1   # arm64 + x86_64 (needs both Rust targets)
```

## Homebrew

The cask is hosted in this repository (`Casks/plainpad.rb`), so tap it directly:

```bash
brew tap benjaminmishra/plainpad https://github.com/benjaminmishra/plainpad.git
brew install --cask plainpad
```

Update the cask's `version` and `sha256` for each release, using the checksum
of the published ZIP. A dedicated `homebrew-plainpad` repository can replace
this later; `brew install --cask benjaminmishra/plainpad/plainpad` will then
work without the explicit tap URL.

## Website

`docs/index.html` is a static one-pager, live at
<https://plainpad.benjaminmishra.dev>. It is deployed by the Cloudflare Pages
project `plainpad`, which is connected to this repository (`main` branch,
output directory `docs`). Serve it locally with:

```bash
python3 -m http.server -d docs 8080
```

## Notes

The app is ad-hoc signed and not notarized. On other Macs, Gatekeeper may warn:
right-click `PlainPad.app` and choose **Open**, or run
`xattr -cr /Applications/PlainPad.app`.
