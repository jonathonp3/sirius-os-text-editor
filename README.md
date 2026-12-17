# Sirius OS Text Editor — Sagitta

**Sagitta** is the native text editor for Sirius OS. It is a Rust GTK4
application built with libadwaita, GtkSourceView 5, and libspelling, matching
the native stack used by Altair and Vega.

Sagitta is a constellation near Aquila, keeping the name in the same sky
region as Altair while staying distinct from the existing Sirius app names.

## Status

The application currently provides:

- A native GTK4/libadwaita window
- Tabbed editing with per-tab unsaved state
- GtkSourceView editing with syntax highlighting, line numbers, and language detection
- New, Open, Save, and Save As actions with keyboard shortcuts
- Find and replace with case-sensitive and regular-expression modes
- libspelling spell checking
- Persistent settings for theme, font, wrapping, line numbers, tab width, and spelling
- An unsaved-change marker in tabs and the window title
- AppImage packaging and a GitHub release workflow

## Build

Fedora:

```bash
sudo dnf install gtk4-devel libadwaita-devel gtksourceview5-devel libspelling-devel
```

Ubuntu:

```bash
sudo apt-get install libgtk-4-dev libadwaita-1-dev libgtksourceview-5-dev libspelling-1-dev
```

Run from source:

```bash
cargo run
```

Checks:

```bash
cargo test --locked
cargo build --locked
```

## Install

Download the latest AppImage from:

```text
https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest
```

The release publishes `Sagitta-<version>.AppImage`, its `.zsync`, and a
SHA-256 checksum.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+N | New document |
| Ctrl+O | Open document |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save As |
| Ctrl+W | Close tab |
| Ctrl+F | Find |
| Ctrl+H | Replace |
| Ctrl+, | Settings |
| Ctrl+Q | Quit |

## Architecture

- **Language:** Rust
- **UI:** GTK4 and libadwaita
- **Editor widget:** GtkSourceView 5
- **Spelling:** libspelling
- **Distribution:** AppImage through the `latest` release

The UI is intentionally in-process and native, like Altair and Vega. Electron
would add a browser runtime for no benefit on the GNOME-first Sirius OS target.
