#!/bin/bash
# Packs the desktop app's Linux release binary as a Debian package.
#
#   desktop/release/package-deb.sh <agency-desktop binary> <output directory> [--release]
#
# Writes <output directory>/agency-desktop_<version>_amd64.deb. The libraries the app needs at run time are named in
# desktop/packaging/README.md, in one line of the form
#
#   <!-- Depends: libasound2t64, libfontconfig1, ... -->
#
# and the package depends on those and on the libc that the binary was linked against. The list is proved to be whole
# by installing the package in a clean system and starting the app (smoke-linux.sh), not by this script.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck source=desktop/release/common.sh
. desktop/release/common.sh

usage() {
  echo "usage: $0 <$app binary> <output directory> [--release]" >&2
  exit 2
}
parse_packaging_args "$@" || usage
command -v dpkg-deb >/dev/null || die "dpkg-deb is required"
require_packaging_files

version="$(package_version "$release")"
description="$(crate_field description)"
homepage="$(crate_field homepage)"

glibc_version="$(LC_ALL=C readelf --version-info --wide "$binary" | sed -n 's/.*GLIBC_\([0-9][0-9.]*\).*/\1/p' | sort -Vu | tail -n 1)"
[ -n "$glibc_version" ] || die "$binary has no GLIBC version requirement"
listed="$(sed -n 's/^<!-- Depends: \(.*\) -->$/\1/p' "$packaging/README.md")"
[ "$(printf '%s\n' "$listed" | grep -c .)" -eq 1 ] || die "$packaging/README.md needs exactly one '<!-- Depends: ... -->' line"
dependencies=("libc6 (>= $glibc_version)")
IFS=',' read -r -a names <<< "$listed"
for name in "${names[@]}"; do
  name="$(printf '%s' "$name" | tr -d '[:space:]')"
  [[ "$name" =~ ^[a-z0-9][a-z0-9+.-]*$ ]] || die "the Depends line of $packaging/README.md has '$name', which is not a package name"
  [ "$name" != libc6 ] || continue
  dependencies+=("$name")
done
depends="$(printf '%s, ' "${dependencies[@]}")"
depends="${depends%, }"

name="${app}_${version}_amd64.deb"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/DEBIAN" "$stage/usr/bin" "$stage/usr/share/applications" "$stage/usr/share/doc/$app" \
  "$stage/usr/share/icons/hicolor/scalable/apps" "$stage/usr/share/icons/hicolor/256x256/apps" "$out"
install -m 755 "$binary" "$stage/usr/bin/$app"
strip --strip-unneeded "$stage/usr/bin/$app"
install -m 644 "$packaging/$app.desktop" "$stage/usr/share/applications/$app.desktop"
install -m 644 "$packaging/$app.svg" "$stage/usr/share/icons/hicolor/scalable/apps/$app.svg"
install -m 644 "$packaging/$app-256.png" "$stage/usr/share/icons/hicolor/256x256/apps/$app.png"
for file in LICENSE-MIT LICENSE-APACHE; do
  install -m 644 "$file" "$stage/usr/share/doc/$app/$file"
done
cat > "$stage/usr/share/doc/$app/copyright" <<'COPYRIGHT'
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Agency

Files: *
Copyright: 2026 Agency Project contributors
License: MIT OR Apache-2.0
Comment: The full license texts are in LICENSE-MIT and LICENSE-APACHE.
COPYRIGHT
cat > "$stage/DEBIAN/control" <<CONTROL
Package: $app
Version: $version
Architecture: amd64
Maintainer: Agency Project <agency@agency.invalid>
Section: utils
Priority: optional
Homepage: $homepage
Depends: $depends
Description: $description
CONTROL
{
  printf '%s (%s) unstable; urgency=medium\n\n' "$app" "$version"
  printf '  * Release %s. The changes are in desktop/CHANGELOG.md of the repository.\n\n' "$version"
  printf ' -- Agency Project <agency@agency.invalid>  %s\n' "$(git log -1 --format=%cD)"
} | gzip -9n > "$stage/usr/share/doc/$app/changelog.gz"
dpkg-deb -Zxz --root-owner-group --build "$stage" "$out/$name" >/dev/null
echo "Wrote $out/$name"
