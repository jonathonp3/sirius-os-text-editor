# Gearlever releases and updates

Gearlever is the supported way to install and update Sagitta. Do not replace
files under `~/.local/appimages/` by hand. Gearlever tracks the AppImage path,
versioned filename, zsync update information, and desktop entry together;
manual replacement makes those records disagree.

## How Gearlever finds an update

Gearlever does not use the release tag embedded in the AppImage. Its GitHub
updater requests:

```text
https://api.github.com/repos/jonathonp3/sirius-os-text-editor/releases/latest
```

It then matches the provider filename pattern:

```text
Sagitta-*.AppImage.zsync
```

GitHub's `/releases/latest` endpoint returns exactly one release: the newest
published, non-prerelease release. Sagitta publishes to the rolling `latest`
release. Do not create another published release that becomes the newest one
and lacks the Sagitta assets; keep `latest` published and non-prerelease.

## Release contract

The release is:

```text
https://github.com/jonathonp3/sirius-os-text-editor/releases/tag/latest
```

It must contain the current:

```text
Sagitta-<version>.AppImage
Sagitta-<version>.AppImage.zsync
Sagitta-<version>.AppImage.sha256
```

The AppImage embeds zsync information pointing at that same `latest` release
(`packaging/package-appimage.sh`). The workflow publishes the AppImage, `.zsync`
and checksum, then prunes previous Sagitta assets so the release cannot keep a
stale build.

## Publishing a new build

Publishing is automated. Pushing to `main` runs
`.github/workflows/sagitta-appimage.yml`, which builds from the committed
source, runs the tests and smoke test, publishes to `latest`, and prunes the
previous version's assets. Do not build or upload locally.

The workflow runs:

```text
.github/workflows/sagitta-appimage.yml
```

Before pushing, bump the version in:

```text
Cargo.toml
Cargo.lock
packaging/org.siriusos.Sagitta.metainfo.xml
```

Never rebuild a release and reuse the old version; Gearlever uses the version
and zsync hash to decide whether an update exists.

Verify that GitHub returns the expected release and assets:

```bash
gh api repos/jonathonp3/sirius-os-text-editor/releases/latest \
  --jq '.tag_name, (.assets[].name)'
```

It must print `latest` and include the current `Sagitta-<version>.AppImage` and
`Sagitta-<version>.AppImage.zsync`. Then update with:

```text
Gearlever → Sagitta → Update
```

After updating, verify the installed version from Gearlever or by running the
managed AppImage with `--version`. Do not fix a failed update by copying a file
into `~/.local/appimages/`.

Manual publishing is only for a broken workflow. First re-run the workflow with
`workflow_dispatch`. If that cannot work, publish only artifacts built from the
committed GitHub source, including the `.AppImage`, `.AppImage.zsync` and
`.AppImage.sha256`, to the existing `latest` release. Replace the previous
version's assets; do not leave old versions visible.

## Local-build rule

Local artifacts are for testing only. They are not the release source of truth.
If a local build fixes a problem, commit the source, rebuild through the
workflow, publish to GitHub, and let Gearlever install that published artifact.
This keeps the installed AppImage, its versioned Gearlever copy, and its update
metadata consistent.

Never copy a local build into `~/.local/appimages/`. That path is tracked by
Gearlever, and replacing the file behind its back desynchronises the recorded
version, the embedded zsync information, and the desktop entry. There is no
repair short of removing and re-adding the app.

## Troubleshooting Gearlever

Check which release GitHub considers latest:

```bash
gh api repos/jonathonp3/sirius-os-text-editor/releases/latest \
  --jq '.tag_name, (.assets[].name)'
```

It must print `latest` and include the AppImage and `.zsync` names.

Check the Gearlever log:

```bash
tail -100 ${XDG_STATE_HOME:-$HOME/.local/state}/gearlever/gearlever.log
```

`found 0 possible file targets` means the latest release does not contain a
filename matching the app's update pattern. Check that the workflow published
the `.AppImage.zsync` to `latest` and did not prune it.

## Application icon and About dialog

The AppImage ships `org.siriusos.Sagitta` icons under its bundled hicolor icon
theme, and the desktop entry uses that same icon name. The About dialog looks up
the application icon and falls back to a 256x256 PNG compiled into the binary.
It no longer depends on the legacy `accessories-text-editor` icon, which modern
host icon themes do not provide consistently and which the AppImage does not
bundle. If the About icon is missing, verify that the AppImage contains
`usr/share/icons/hicolor/256x256/apps/org.siriusos.Sagitta.png` and that the
desktop entry's `Icon` is `org.siriusos.Sagitta`.

## Related

- [README](../README.md)
- [AppImage workflow](../.github/workflows/sagitta-appimage.yml)
- [AppImage packaging](../packaging/package-appimage.sh)
- [Release metadata](../packaging/org.siriusos.Sagitta.metainfo.xml)
