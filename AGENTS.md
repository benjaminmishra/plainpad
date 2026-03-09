# PlainPad Agent Guide

## Purpose

This repository builds and packages `PlainPad`, a minimal macOS plaintext note app built with Zig and Cocoa.

## Preferred Interface

Use the root CLI entrypoint:

```bash
./plainpad <command>
```

Do not guess build commands when the CLI already exposes them.

## Stable Commands

- `./plainpad help`
- `./plainpad help-json`
- `./plainpad doctor`
- `./plainpad doctor --json`
- `./plainpad build`
- `./plainpad run`
- `./plainpad open-app`
- `./plainpad open-file /absolute/path/to/file.txt`
- `./plainpad package`
- `./plainpad paths`
- `./plainpad paths --json`

## Output Contract

- `help-json`, `doctor --json`, and `paths --json` return a single JSON object.
- Successful commands exit with code `0`.
- Build artifacts are written under `zig-out/`.
- Zig global cache defaults to `/tmp/plainpad-zig-cache` through the CLI.

## Important Paths

- App bundle: `zig-out/PlainPad.app`
- Raw binary: `zig-out/bin/PlainPad`
- ZIP package: `zig-out/PlainPad-macOS.zip`
- Default note file: `~/Library/Application Support/PlainPad/default-note.txt`

## Common Tasks

Build:

```bash
./plainpad build
```

Open the app:

```bash
./plainpad open-app
```

Create a distributable ZIP:

```bash
./plainpad package
```
