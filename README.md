# PlainPad

PlainPad is a minimal macOS plaintext notes app built with Zig and Cocoa.

## What it does

- Opens a native macOS window with a plain text editor
- Autosaves to `~/Library/Application Support/PlainPad/default-note.txt`
- Supports `New`, `Open`, `Save`, and `Save As...`
- Stores note file operations in Zig and uses Cocoa for the editor UI

## Requirements

- macOS
- Xcode Command Line Tools
- Zig 0.13.0 or newer

Zig is not currently installed in this workspace, so you will need to install it first. On macOS the simplest path is usually:

```bash
brew install zig
```

## Run

```bash
cd /Users/benjaminmishra/Code/Personal/plainpad-zig
zig build run
```

## Build

```bash
cd /Users/benjaminmishra/Code/Personal/plainpad-zig
zig build
```

This now produces both:

- `zig-out/bin/PlainPad`
- `zig-out/PlainPad.app`
- `zig-out/PlainPad-macOS.zip` when using the packaging script

## Launch The App Bundle

```bash
open /Users/benjaminmishra/Code/Personal/plainpad-zig/zig-out/PlainPad.app
```

## Package For Sharing

```bash
cd /Users/benjaminmishra/Code/Personal/plainpad-zig
./scripts/package_app.sh
```

The package script performs an ad-hoc signature and creates `zig-out/PlainPad-macOS.zip`.
