# Sirius OS Text Editor — Sagitta

**Sagitta** is the native text editor for Sirius OS. It is a Rust GTK4
application built with libadwaita, GtkSourceView 5, and libspelling, matching
the native stack used by Altair and Vega.

Sagitta is a constellation near Aquila, keeping the name in the same sky
region as Altair while staying distinct from the existing Sirius app names.

## Status

Initial scaffold. The application currently provides:

- A native GTK4/libadwaita window
- GtkSourceView editing with syntax highlighting and line numbers
- New, Open, and Save actions with keyboard shortcuts
- Automatic language detection from the file name
- libspelling spell checking
- An unsaved-change marker in the title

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

## Architecture

- **Language:** Rust
- **UI:** GTK4 and libadwaita
- **Editor widget:** GtkSourceView 5
- **Spelling:** libspelling
- **Distribution:** native desktop app; AppImage packaging planned

The UI is intentionally in-process and native, like Altair and Vega. Electron
would add a browser runtime for no benefit on the GNOME-first Sirius OS target.
