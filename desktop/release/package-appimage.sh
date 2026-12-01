#!/bin/bash
# Packs the desktop app's Linux release binary as an AppImage. The image holds the app and its desktop entry and icons;
# the shared libraries are the system's, the same as the Debian package names in its Depends.
#
#   APPIMAGETOOL=<tool> APPIMAGE_RUNTIME=<runtime> desktop/release/package-appimage.sh <agency-desktop binary> <output directory> [--release]
#
# Writes <output directory>/agency-desktop-<version>-x86_64.AppImage. The tool and the runtime come from
# fetch-appimage-tools.sh. The tool is itself an AppImage, which a runner without FUSE runs by extracting itself first.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=desktop/release/common.sh
. desktop/release/common.sh

usage() {
  echo "usage: APPIMAGETOOL=<tool> APPIMAGE_RUNTIME=<runtime> $0 <$app binary> <output directory> [--release]" >&2
  exit 2
}
parse_packaging_args "$@" || usage
: "${APPIMAGETOOL:?set APPIMAGETOOL to the appimagetool that fetch-appimage-tools.sh wrote}"
: "${APPIMAGE_RUNTIME:?set APPIMAGE_RUNTIME to the runtime that fetch-appimage-tools.sh wrote}"
[ -x "$APPIMAGETOOL" ] || die "$APPIMAGETOOL is not an executable file"
[ -f "$APPIMAGE_RUNTIME" ] || die "$APPIMAGE_RUNTIME is not a file"
require_packaging_files

version="$(package_version "$release")"
name="$app-$version-x86_64.AppImage"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
dir="$stage/$app.AppDir"
mkdir -p "$dir/usr/bin" "$dir/usr/share/applications" "$dir/usr/share/icons/hicolor/scalable/apps" "$dir/usr/share/icons/hicolor/256x256/apps" "$out"
install -m 755 "$binary" "$dir/usr/bin/$app"
strip --strip-unneeded "$dir/usr/bin/$app"
install -m 644 "$packaging/$app.desktop" "$dir/$app.desktop"
install -m 644 "$packaging/$app.desktop" "$dir/usr/share/applications/$app.desktop"
install -m 644 "$packaging/$app.svg" "$dir/$app.svg"
install -m 644 "$packaging/$app.svg" "$dir/usr/share/icons/hicolor/scalable/apps/$app.svg"
install -m 644 "$packaging/$app-256.png" "$dir/$app.png"
install -m 644 "$packaging/$app-256.png" "$dir/usr/share/icons/hicolor/256x256/apps/$app.png"
ln -s "$app.png" "$dir/.DirIcon"
cat > "$dir/AppRun" <<'APPRUN'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/agency-desktop" "$@"
APPRUN
chmod 755 "$dir/AppRun"
ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run --no-appstream --runtime-file "$APPIMAGE_RUNTIME" "$dir" "$out/$name" >&2
[ -s "$out/$name" ] || die "appimagetool wrote no $out/$name"
chmod 755 "$out/$name"
echo "Wrote $out/$name"
