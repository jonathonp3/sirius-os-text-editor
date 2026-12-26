# Sirius OS Text Editor — Sagitta

**Sagitta** is the native text editor for Sirius OS. It is a Rust GTK4
application built with libadwaita, GtkSourceView 5, and libspelling, matching
the native stack used by Altair and Vega.

Sagitta is a constellation near Aquila, keeping the name in the same sky
region as Altair while staying distinct from the existing Sirius app names.

**Download:** [Sagitta 0.1.22 AppImage](https://github.com/jonathonp3/sirius-os-text-editor/releases/download/latest/Sagitta-0.1.22.AppImage) · [Latest release](https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest)

## Status

The application currently provides:

- A native GTK4/libadwaita window
- Tabbed editing with per-tab unsaved state
- GtkSourceView editing with syntax highlighting, line numbers, and language detection
- New tab (`Ctrl+T`), new document (`Ctrl+N`), Open, Save, Save As, and Print actions with keyboard shortcuts
- Remember the last Save/Save As folder across sessions for new documents and dialogs
- Paste file and folder paths copied from a file manager
- Undo (`Ctrl+Z`) and redo (`Ctrl+Shift+Z` / `Ctrl+Y`)
- Find and replace with case-sensitive and regular-expression modes
- Command-line `--line` and `--search` jump-to-match support for file-manager integration
- libspelling spell checking
- Persistent settings for window theme, editor theme, font, auto indentation, tabs/spaces, spaces per tab, spaces per indent, line wrap, right margin, line numbers, spelling, and window recoloring
- Default editor theme: Golden Sand
- Custom GtkSourceView 5 themes through Settings → Import custom theme
- Settings option to make Sagitta the default text editor
- Window recoloring derived from the selected editor theme, matching GNOME Text Editor’s lighter Golden Sand backgrounds
- Settings switch to keep the headerbar/top bar, tabs, search bar, and document-path status bar on the system theme while the window body remains recolored
- Optional overall document map (minimap)
- Restore Session: reopen tabs, cursor positions, and unsaved drafts at next launch
- Detect external file changes: unmodified tabs reload automatically, and modified tabs prompt before reloading
- Optional recovery copies of unsaved files to a chosen folder when the app closes
- An unsaved-change marker in tabs and the window title
- Visible borders and spacing around editor tabs so each tab is distinguishable
- AppImage packaging and a GitHub release workflow

See [THEME_GUIDE.md](THEME_GUIDE.md) for the GtkSourceView 5 style-scheme
format, GTK-theme adaptation guidance, and an agent checklist.

When **Restore Session** is enabled, the current tabs and unsaved drafts are
stored in `~/.local/share/sagitta/session.json`. **Save unsaved files on close**
is optional and off by default; choose a recovery folder in Settings if you
want file copies written there before the app exits.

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

Gearlever is the supported way to install and update Sagitta. See
[docs/gearlever-releases.md](docs/gearlever-releases.md) for the release
contract and update procedure.

For manual testing, download the latest AppImage from:

```text
https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest
```

The release publishes `Sagitta-<version>.AppImage`, its `.zsync`, and a
SHA-256 checksum.

## Command-line integration

Other Sirius apps, including Vela, can open a text file at a match:

```bash
sagitta --line 42 --search "needle" FILE
sagitta --line 42 --search "needle.*target" --regex FILE
sagitta --search "Needle" --case-sensitive FILE
```

`--line` is 1-based. `--case-sensitive` and `--regex` apply to `--search`.
Requests are forwarded to an already-running Sagitta instance.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+T | New tab |
| Ctrl+N | New document |
| Ctrl+O | Open document |
| Ctrl+S | Save |
| Ctrl+Shift+S | Save As |
| Ctrl+P | Print |
| Ctrl+W | Close tab |
| Ctrl+Z | Undo |
| Ctrl+Shift+Z / Ctrl+Y | Redo |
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
