# GtkSourceView 5 Theme Guide

This guide explains how Sagitta themes work and how an agent or maintainer
should build custom syntax-highlighting themes.

## Key fact: GTK themes are not GtkSourceView themes

A GTK4/libadwaita theme controls widgets such as windows, buttons, entries,
popovers, header bars, and focus rings. GtkSourceView 5 syntax highlighting is
controlled by a separate **style scheme** XML file.

The two systems are independent. A GTK4 theme cannot be imported directly as a
GtkSourceView scheme, and Sagitta's custom-theme picker does not accept GTK CSS
files.

What you can do is **adapt** a GTK theme's palette:

1. Read the source theme's CSS and extract its background, foreground, surface,
   accent, success, warning, error, and muted colors.
2. Map those colors to GtkSourceView's semantic roles.
3. Write a GtkSourceView style-scheme XML file.

That keeps a custom palette consistent without requiring an unreliable CSS
parser.

## How Sagitta loads themes

Sagitta uses GtkSourceView's `StyleSchemeManager`.

- The built-in default is **Golden Sand** in
  `themes/solarized-light-golden-sand.xml`.
- At startup the default XML is embedded in the binary and written to:

  ```text
  ~/.local/share/sagitta/styles/solarized-light-golden-sand.xml
  ```

- The app prepends `~/.local/share/sagitta/styles` to the style-scheme search
  path.
- The selected editor theme is stored in `~/.config/sagitta/settings.json` as
  `source_theme`.
- **Settings → Editor theme** lets the user select any discovered scheme.
- **Settings → Import custom theme** opens a file picker for a GtkSourceView 5
  XML file, validates its scheme id, copies it into the app's style directory,
  refreshes the manager, and applies it.

The window theme setting (System / Light / Dark) is separate from the editor
theme. GtkSourceView does not automatically follow libadwaita's color scheme, so
the editor scheme must be chosen independently.

## Minimum theme file

Save themes as XML with a `.xml` file name. The `<style-scheme id="...">` value
must match the filename without `.xml`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<style-scheme id="amber-night" _name="Amber Night" version="1.0">
  <author>Sirius OS</author>
  <_description>Warm dark theme</_description>

  <color name="bg" value="#1b1712"/>
  <color name="fg" value="#eadfca"/>
  <color name="muted" value="#9b8e78"/>
  <color name="amber" value="#e6a532"/>
  <color name="rose" value="#d9777f"/>
  <color name="sage" value="#9fbd83"/>

  <style name="text" foreground="fg" background="bg"/>
  <style name="selection" foreground="bg" background="amber"/>
  <style name="cursor" foreground="fg"/>
  <style name="current-line" background="#282119"/>
  <style name="line-numbers" foreground="muted" background="#211b15"/>
  <style name="search-match" foreground="bg" background="amber"/>

  <style name="def:comment" foreground="muted" italic="true"/>
  <style name="def:string" foreground="sage"/>
  <style name="def:keyword" foreground="amber" bold="true"/>
  <style name="def:type" foreground="rose"/>
  <style name="def:function" foreground="fg" bold="true"/>
  <style name="def:constant" foreground="amber"/>
  <style name="def:operator" foreground="fg"/>
  <style name="def:preprocessor" foreground="rose"/>
  <style name="def:heading" foreground="amber" bold="true"/>
  <style name="def:link-text" foreground="amber" underline="single"/>
</style-scheme>
```

## Required structure

The root element must be:

```xml
<style-scheme id="my-theme" _name="My Theme" version="1.0">
```

- `id`: unique theme id; must match the filename (`my-theme.xml`).
- `_name`: display name shown in theme pickers.
- `version`: use `1.0`.
- `<color name="..." value="#rrggbb"/>` defines reusable palette names.
- `<style name="..." foreground="..." background="..."/>` defines visual roles.
  A style can use either a named palette color or a literal `#rrggbb` value.
- `use-style="other-style"` reuses an earlier style definition.

Use double quotes and escape XML entities such as `&amp;` if needed.

## Important style names

Start with these global styles; without them the editor can look broken:

| Style | Purpose |
| --- | --- |
| `text` | Default editor foreground and background |
| `selection` | Selected text |
| `cursor` | Insertion cursor |
| `current-line` | Highlight behind the cursor line |
| `line-numbers` | Gutter text and background |
| `line-numbers-border` | Gutter separator |
| `current-line-number` | Active line number |
| `search-match` | Search results |
| `bracket-match` | Matching bracket |
| `bracket-mismatch` | Mismatched bracket |
| `right-margin` | Guide at the right margin |
| `background-pattern` | Alternate background pattern |

Common syntax roles (styles shared by many languages):

| Style | Typical role |
| --- | --- |
| `def:comment` | Comments |
| `def:string` | Strings |
| `def:constant` | Constants and numbers |
| `def:keyword` | Keywords and control flow |
| `def:statement` | Statements |
| `def:identifier` | Identifiers |
| `def:type` | Types |
| `def:function` | Functions and methods |
| `def:operator` | Operators |
| `def:preprocessor` | Preprocessor directives |
| `def:special-char` | Escapes and special characters |
| `def:error` | Errors |
| `def:note` | Notes and warnings |
| `def:builtin` | Built-ins |

Markdown and prose roles worth setting explicitly:

| Style | Typical role |
| --- | --- |
| `def:heading` | Headings |
| `def:thematic-break` | Horizontal rules |
| `def:preformatted-section` | Fenced/preformatted text |
| `def:list-marker` | List markers |
| `def:emphasis` | Italic text |
| `def:strong-emphasis` | Bold text |
| `def:inline-code` | Inline code |
| `def:link-text` | Link text |
| `def:link-symbol` | Link indicators |
| `def:link-destination` | Link targets |
| `def:insertion` | Inserted diff lines |
| `def:deletion` | Deleted diff lines |

Language-specific styles can override the generic roles, for example
`c:preprocessor`, `xml:element-name`, `rust:path`, `python:builtin`, or
`diff:added-line`.

## Adapting a GTK4 theme

Do not edit or translate GTK CSS selectors directly. Treat the GTK theme as a
palette source:

| GTK palette role | GtkSourceView use |
| --- | --- |
| window / view background | `text` background, `line-numbers` background |
| window / view foreground | `text` foreground, `cursor` |
| selected background | `selection` background |
| selected foreground | `selection` foreground |
| accent / accent fg | `def:keyword`, `def:heading`, `search-match` |
| error | `def:error`, `bracket-mismatch` |
| success | `def:string`, `diff:added-line` |
| warning / orange | `def:constant`, `def:statement` |
| muted / dim | `def:comment`, `line-numbers` foreground |
| border / surface | `current-line`, `line-numbers-border` |

For a high-contrast result, keep the background/foreground pair at a strong
difference and avoid using the same dark color for both a style's foreground
and its background.

## Adding a bundled theme

User themes should be imported through the UI; no code change is needed.

To add a theme that ships with Sagitta:

1. Add `themes/<id>.xml` with matching file name and scheme id.
2. If it should be the default, update `DEFAULT_THEME` and the embedded XML in
   `src/themes.rs`.
3. To ship additional built-in themes, embed their XML with `include_str!` and
   write them into the app style directory in `themes::manager()`.

The current release embeds `themes/solarized-light-golden-sand.xml` as the
default.

## Checking a theme

1. Put the file in `themes/` while developing, or choose it with
   **Settings → Import custom theme**.
2. Open files in Rust, Markdown, JSON, and shell script.
3. Check:
   - normal text and selection contrast
   - current-line and line-number contrast
   - comments, strings, keywords, types, and constants
   - Markdown headings, inline code, links, and fenced blocks
   - search highlights and bracket matching
   - spell-check underlines remain visible
4. Confirm the XML is valid and that the scheme id matches the filename.

## Agent checklist

When asked to build a custom theme, an agent should:

1. Identify the source palette (GTK CSS file, screenshot, or named palette).
2. Derive the semantic colors for background, surface, foreground, muted,
   accent, success, warning, error, and selection.
3. Pick a unique kebab-case id and matching filename.
4. Write the GtkSourceView XML with all global styles and the shared `def:*`
   styles.
5. Prefer named `<color>` entries so later adjustments are easy.
6. Validate XML and file/id agreement.
7. Import it in Sagitta and test against at least Markdown, Rust, JSON, and
   shell files.

If the source is a GTK4 theme, explain that it is being **adapted**, not
imported directly: GTK CSS is widget styling, while GtkSourceView uses style
schemes.
