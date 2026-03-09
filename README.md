# PlainPad

PlainPad is a small macOS plaintext notes app built with Zig for note storage and Cocoa/AppKit for the native editor window.

It is intentionally narrow in scope:

- Plain text only
- Native macOS window and menus
- Autosave for a default note
- Light, Dark, and System theme support
- Local packaging into a `.app` bundle and ZIP archive

## Features

- Native editor with `New`, `Open`, `Save`, and `Save As...`
- Autosaves the default note to `~/Library/Application Support/PlainPad/default-note.txt`
- Theme switching through `View > Theme > System|Light|Dark`
- Build output as both a raw binary and a proper macOS `.app`
- Ad-hoc packaging flow for local distribution

## Requirements

- macOS
- Xcode Command Line Tools
- Zig 0.15.2 or newer

Install Zig on macOS with Homebrew if needed:

```bash
brew install zig
```

## Quick Start

From the repository root:

```bash
./plainpad build
./plainpad open-app
```

## CLI

This repository includes a root CLI entrypoint designed for both humans and automation:

```bash
./plainpad <command>
```

Available commands:

- `help`
- `help-json`
- `doctor`
- `build`
- `run`
- `open-app`
- `open-file`
- `package`
- `paths`
- `clean`

### Human Help

```bash
./plainpad help
```

### AI-Friendly Help

Machine-readable metadata:

```bash
./plainpad help-json
```

Machine-readable environment and artifact checks:

```bash
./plainpad doctor --json
./plainpad paths --json
```

These JSON outputs are intended to let tools and agents discover:

- supported commands
- build artifact locations
- environment assumptions
- prerequisite status

## Common Commands

Build the project:

```bash
./plainpad build
```

Run the raw binary:

```bash
./plainpad run
```

Open the macOS app bundle:

```bash
./plainpad open-app
```

Open a specific plaintext file by absolute path:

```bash
./plainpad open-file /absolute/path/to/note.txt
```

Shortcut form:

```bash
./plainpad /absolute/path/to/note.txt
```

Create a distributable ZIP:

```bash
./plainpad package
```

Inspect important paths:

```bash
./plainpad paths
./plainpad paths --json
```

Inspect local readiness:

```bash
./plainpad doctor
./plainpad doctor --json
```

Clean local build artifacts:

```bash
./plainpad clean
```

## Build Artifacts

After `./plainpad build`, the main outputs are:

- `zig-out/bin/PlainPad`
- `zig-out/PlainPad.app`

After `./plainpad package`, the ZIP output is:

- `zig-out/PlainPad-macOS.zip`

## Project Layout

- `plainpad`: primary CLI entrypoint
- `build.zig`: Zig build configuration
- `src/note_store.zig`: note file persistence logic
- `src/macos/main.m`: Cocoa/AppKit application
- `src/macos/Info.plist`: app bundle metadata
- `src/macos/PlainPad.icns`: app icon
- `scripts/package_app.sh`: compatibility wrapper around `./plainpad package`
- `scripts/generate_icon.swift`: icon source generator
- `AGENTS.md`: concise repo instructions for AI agents

## Notes For Agents

If you are using this repository programmatically:

- Prefer `./plainpad` over raw `zig build` or ad-hoc shell commands
- Use `./plainpad help-json` for capability discovery
- Use `./plainpad doctor --json` before build or package steps
- Use `./plainpad paths --json` instead of inferring artifact locations

## Packaging Notes

`./plainpad package` performs ad-hoc signing and creates a ZIP archive for local distribution.

This is not the same as Developer ID signing or Apple notarization. On other Macs, Gatekeeper may still warn unless the app is properly signed and notarized with Apple developer credentials.
