#!/bin/bash
set -euo pipefail

APP=sagitta
APP_ID=org.siriusos.Sagitta
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)

APPDIR=$(mktemp -d)
chmod 755 "$APPDIR"
trap 'rm -rf "$APPDIR"' EXIT

mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/metainfo"

install -m755 "$TARGET/release/$APP" "$APPDIR/usr/bin/$APP"
install -m644 "$ROOT/packaging/$APP_ID.desktop" "$APPDIR/usr/share/applications/$APP_ID.desktop"
install -m644 "$ROOT/packaging/$APP_ID.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"
install -m644 "$ROOT/packaging/$APP_ID.png" "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APP_ID.png"
install -m644 "$ROOT/packaging/$APP_ID.metainfo.xml" "$APPDIR/usr/share/metainfo/$APP_ID.metainfo.xml"
printf 'X-AppImage-Version=%s\n' "$VERSION" >> "$APPDIR/usr/share/applications/$APP_ID.desktop"

# The build runner's libspelling and ICU sonames are not the same as the
# Fedora host's. Keep them inside the AppImage so the executable resolves
# against the versions it was built with.
mkdir -p "$APPDIR/usr/lib"
for name in libspelling-1.so libicuuc.so libicui18n.so libicudata.so; do
  lib=$(ldconfig -p 2>/dev/null | awk -v n="$name" '$1 ~ ("^" n "[.0-9]+$") && !found {print $NF; found=1}')
  [ -n "$lib" ] && [ -f "$lib" ] && install -Dm755 "$lib" "$APPDIR/usr/lib/$(basename "$lib")"
done

# Bundle hunspell dictionaries for the spell checker.
SPELL_DIR="$APPDIR/usr/share/hunspell"
mkdir -p "$SPELL_DIR"
for locale in en_US en_GB en_AU; do
  for ext in aff dic; do
    src="/usr/share/hunspell/${locale}.${ext}"
    if [ -f "$src" ]; then
      install -Dm644 "$src" "$SPELL_DIR/${locale}.${ext}"
    fi
  done
done

cp "$APPDIR/usr/share/applications/$APP_ID.desktop" "$APPDIR/$APP_ID.desktop"
cp "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg" "$APPDIR/$APP_ID.svg"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APP_ID.png" "$APPDIR/$APP_ID.png"
cp "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APP_ID.png" "$APPDIR/.DirIcon"

cat > "$APPDIR/AppRun" <<'RUN'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
export LD_LIBRARY_PATH="$HERE/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export XDG_DATA_DIRS="$HERE/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$HERE/usr/bin/sagitta" "$@"
RUN
chmod +x "$APPDIR/AppRun"
chmod -R a+rX "$APPDIR"

TOOL="${APPIMAGETOOL:-$TARGET/appimagetool-x86_64.AppImage}"
if [ ! -x "$TOOL" ]; then
  curl -fsSL --retry 3 -o "$TOOL" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$TOOL"
fi
TOOL=$(readlink -f "$TOOL")

mkdir -p "$ROOT/dist"
(
  cd "$ROOT/dist"
  ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" -n \
    -u "gh-releases-zsync|jonathonp3|sirius-os-text-editor|latest|Sagitta-*.AppImage.zsync" \
    "$APPDIR" "Sagitta-$VERSION.AppImage"
)

IMAGE="$ROOT/dist/Sagitta-$VERSION.AppImage"
if command -v zsyncmake >/dev/null 2>&1; then
  zsyncmake -u "gh-releases-zsync|jonathonp3|sirius-os-text-editor|latest|Sagitta-*.AppImage.zsync" \
    -o "$IMAGE.zsync" "$IMAGE"
fi
