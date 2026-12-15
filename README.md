# PlainPad

A minimal macOS plaintext notes app with a native **SwiftUI** interface and a **Rust** core.

It is intentionally narrow in scope:

- Plain text only
- Native macOS window and menus
- Autosave for the current note
- Light, Dark, and System theme support
- Local packaging into a `.app` bundle and ZIP archive

## Features

- Up to 10 tabs at a time, each an independent text buffer
- Native editor with `New Tab`, `Open`, `Save`, and `Save As...`
- Autosaves each tab back to its file
- Opens `.txt` and other plain-text files from the app, Finder, or the command line
- Theme switching through `View > Theme > System|Light|Dark`
- Build output as both a raw binary and a proper macOS `.app`

## Requirements

- macOS 12 or newer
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
| `make package` | Build and zip the app into `dist/` with a SHA-256 checksum |
| `make paths` | Print build artifact locations |
| `make doctor` | Print local toolchain status |
| `make clean` | Remove build artifacts |

## Project Layout

- `app/`: SwiftUI application and Swift package
  - `Sources/PlainPadApp/`: app entry point, views, menus, AppKit delegate
  - `Sources/PlainPadKit/`: document model, theme, note storage protocol
  - `Sources/CPlainPadCore/`: C module exposing the Rust ABI to Swift
  - `Tests/PlainPadTests/`: Swift unit tests
- `core/`: Rust note storage library and its tests
- `assets/PlainPad.icns`: app icon
- `docs/`: one-page website (deployed to Cloudflare)
- `Casks/plainpad.rb`: Homebrew cask (tap hosted in this repo)
- `.github/workflows/release.yml`: tag-triggered release build
- `VERSION`: release version, single source of truth
- `CHANGELOG.md`: release notes

## Architecture

`core/src/note.rs` owns where notes live and how they are read/written.
`core/src/lib.rs` exposes it through the C ABI declared in
`app/Sources/CPlainPadCore/include/plainpad_core.h`; that header is the single
contract between Rust and Swift. On the Swift side, `NoteStorage` is the
persistence boundary: `RustNoteStorage` implements it for the real core, and
tests substitute an in-memory fake, so `NoteDocument` is tested without a UI or
a compiled Rust library.

## Testing

```bash
make test
```

Rust tests cover the file storage (`cargo test` in `core/`). Swift tests cover
the document model and theme behavior (`swift test` in `app/`).

## Packaging and Release

Releases are published by `.github/workflows/release.yml`: push a `v*` tag and
the workflow runs both test suites, builds a universal app, and attaches
`PlainPad-v<VERSION>-macos-universal.zip` to a GitHub release.

```bash
git tag -a v0.1.0 -m "PlainPad v0.1.0"
git push origin v0.1.0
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

Update the cask's `version` and `sha256` for each release (`make cask-checksum`
prints the checksum of the local ZIP). A dedicated `homebrew-plainpad`
repository can replace this later; `brew install --cask
benjaminmishra/plainpad/plainpad` will then work without the explicit tap URL.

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
