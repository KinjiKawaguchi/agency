#!/bin/bash
# Downloads the tools that make an AppImage, at the versions and hashes pinned here, and refuses any file whose
# SHA-256 is not the pinned one. Nothing is taken from a moving "latest": a change of a version is a change of this file.
#
#   desktop/release/fetch-appimage-tools.sh <directory>
#
# Writes <directory>/appimagetool and <directory>/runtime-x86_64 (the runtime that is put in front of the image, so that
# appimagetool does not download one itself).
set -euo pipefail

tool_url=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
tool_sha256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

[ $# -eq 1 ] || { echo "usage: $0 <directory>" >&2; exit 2; }
mkdir -p "$1"
cd "$1"

fetch() { # fetch <url> <sha256> <file>
  curl --fail-with-body --silent --show-error --location --proto '=https' --tlsv1.2 --output "$3" "$1"
  printf '%s  %s\n' "$2" "$3" | sha256sum --check --strict --status || {
    echo "$3 is not the file that this script pins (SHA-256 $2)" >&2
    rm -f "$3"
    exit 1
  }
}
fetch "$tool_url" "$tool_sha256" appimagetool
fetch "$runtime_url" "$runtime_sha256" runtime-x86_64
chmod +x appimagetool
echo "Wrote $PWD/appimagetool and $PWD/runtime-x86_64"
