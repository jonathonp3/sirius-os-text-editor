# Sirius OS Text Editor — Sagitta

**Sagitta** is the native text editor for Sirius OS. It is a Rust GTK4
application built with libadwaita, GtkSourceView 5, and libspelling, matching
the native stack used by Altair and Vega.

Sagitta is a constellation near Aquila, keeping the name in the same sky
region as Altair while staying distinct from the existing Sirius app names.

**Download:** [Sagitta 0.1.29 AppImage](https://github.com/jonathonp3/sirius-os-text-editor/releases/download/latest/Sagitta-0.1.29.AppImage) · [Latest release](https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest)

## Status

The application currently provides:

- A native GTK4/libadwaita window
- GNOME-style tabs with per-tab unsaved state and built-in close controls
- GtkSourceView editing with syntax highlighting, line numbers, and language detection
- New tab (`Ctrl+T`), new document (`Ctrl+N`), Open, Save, Save As, and Print actions with keyboard shortcuts
- Opening a folder shows a clear message instead of failing with an OS directory-read error, and leaves the current document unchanged
- Empty command-line path arguments from launcher field codes are ignored instead of opening the current directory
- Searchable recent documents in the Open popover (`Ctrl+K`), with removal and graceful skipping of missing files
- Remember the last Save/Save As folder across sessions for new documents and dialogs
- Paste file and folder paths copied from a file manager
- Undo (`Ctrl+Z`) and redo (`Ctrl+Shift+Z` / `Ctrl+Y`)
- Find and replace in a bottom search bar with case-sensitive and regular-expression options in a search-options popover
- Command-line `--line` and `--search` jump-to-match support for file-manager integration
- Live agent support through an MCP stdio server and local control socket; agents can read and edit open buffers, including unsaved documents
- libspelling spell checking
- Persistent settings for window theme, editor theme, font, auto indentation, tabs/spaces, spaces per tab, spaces per indent, line wrap, right margin, line numbers, spelling, and window recoloring
- Default editor theme: Golden Sand
- Custom GtkSourceView 5 themes through Settings → Import custom theme
- Settings option to make Sagitta the default text editor
- Window recoloring derived from the selected editor theme, matching GNOME Text Editor’s lighter Golden Sand backgrounds
- Automatic Sweet and Space-dark libadwaita overlays when **Window theme** is **System**; the overlay takes precedence over editor-driven recoloring while active
- Settings switch to keep the headerbar/top bar, search bar, and document-path status bar on the system theme while the window body remains recolored
- Optional overall document map (minimap)
- Restore Session: reopen tabs, cursor positions, and unsaved drafts at next launch
- Detect external file changes: unmodified tabs reload automatically, and modified tabs prompt before reloading
- Optional recovery copies of unsaved files to a chosen folder when the app closes
- An unsaved-change marker in tabs and the window title
- AppImage packaging and a GitHub release workflow

See [THEME_GUIDE.md](THEME_GUIDE.md) for the GtkSourceView 5 style-scheme
format, GTK-theme adaptation guidance, and an agent checklist.

When **Restore Session** is enabled, the current tabs and unsaved drafts are
stored in `~/.local/share/sagitta/session.json`. **Save unsaved files on close**
is optional and off by default; choose a recovery folder in Settings if you
want file copies written there before the app exits.

Recent documents use the standard GTK recent-files list
(`~/.local/share/recently-used.xbel`) and are independent of tabs and session
restore.

## Theme integration

Sagitta follows GNOME's GTK theme and light/dark color scheme and includes
bundled libadwaita overlays for the Sweet family and Space-dark. Automatic
matching applies when **Window theme → System**. The GtkSourceView editor
theme and its window recoloring remain separate; while a Sweet/Space overlay
is active, the overlay takes precedence over window recoloring.

Selecting a supported theme with the Quick Theme Switcher extension—or
changing `gtk-theme` or `color-scheme` another way—updates the open window
without a restart. There is no per-app switch to enable. Themes without a
bundled overlay use their own libadwaita CSS when present, otherwise
libadwaita's default colors. Per-user overrides live at
`~/.local/share/themes/<gtk-theme>/libadwaita/{light,dark}.css`.

See [App theme integration](https://github.com/jonathonp3/sirius-os-themes/blob/main/docs/app-theme-integration.md)
for the switch flow, bundled variants, and resolution order.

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

### COPR RPM (Wolf-OS)

Sagitta is also available from COPR as `sirius-os-text-editor`:

```bash
sudo curl -Lo /etc/yum.repos.d/_copr_jonathonp3-sirius-os.repo \
  "https://copr.fedorainfracloud.org/coprs/jonathonp3/sirius-os/repo/fedora-$(rpm -E %fedora)/jonathonp3-sirius-os-fedora-$(rpm -E %fedora).repo"
sudo rpm-ostree install sirius-os-text-editor
sudo systemctl reboot
```

Release tags are `v<version>`; pushing a tag builds an SRPM with vendored
Cargo dependencies, submits it to COPR, and attaches it to a draft GitHub
release. The RPM uses the system GtkSourceView/libspelling/ICU stack and
Hunspell English dictionaries.

For manual testing, download the latest AppImage from:

```text
https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest
```

The release publishes `Sagitta-<version>.AppImage`, its `.zsync`, and a
SHA-256 checksum.

The AppImage is built in GitHub Actions inside a Fedora 45 container using
Fedora's GTK4, libadwaita, GtkSourceView 5, libspelling, and ICU development
packages. The installed AppImage uses the host Fedora libraries; it no longer
bundles duplicate libspelling and ICU copies.

## Command-line integration

Other Sirius apps, including Vela, can open a text file at a match:

```bash
sagitta --line 42 --search "needle" FILE
sagitta --line 42 --search "needle.*target" --regex FILE
sagitta --search "Needle" --case-sensitive FILE
```

`--line` is 1-based. `--case-sensitive` and `--regex` apply to `--search`.
Requests are forwarded to an already-running Sagitta instance.

## Agent support

Run Sagitta as a stdio MCP server:

```bash
sagitta --mcp
```

The MCP process controls the running Sagitta editor and exposes tools to list,
read, open, edit, save, and activate its real documents. Edits apply to unsaved
buffers as one normal undo group; saving is a separate explicit tool call.

See [docs/AGENT.md](docs/AGENT.md) for the tool list, socket protocol, edit
offset rules, and safety notes.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+T | New tab |
| Ctrl+N | New document |
| Ctrl+O | Open document |
| Ctrl+K | Open the recent-documents popover |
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
