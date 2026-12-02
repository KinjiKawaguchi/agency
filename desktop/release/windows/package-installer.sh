#!/bin/bash
# Builds the Windows installer of the desktop app with Inno Setup (desktop/release/windows/agency-desktop.iss), from the
# app's agency-desktop.exe. It runs in Git Bash on the hosted Windows runner, which has Inno Setup.
#
#   desktop/release/windows/package-installer.sh <agency-desktop.exe> <output directory> [--release]
#
# Writes <output directory>/agency-desktop-<version>-x64-setup.exe. A release (--release) needs the tag desktop-v<version>
# at HEAD and is named with the plain version; any other build carries the short commit, which sorts after that release.
# ISCC names the compiler when it is not on PATH or at its usual place. The installer is not signed here.
set -euo pipefail

usage() { echo "usage: $0 <agency-desktop.exe> <output directory> [--release]" >&2; exit 2; }
[ $# -ge 2 ] && [ $# -le 3 ] || usage
release=0
if [ $# -eq 3 ]; then [ "$3" = "--release" ] || usage; release=1; fi
here="$(cd "$(dirname "$0")" && pwd)"
binary="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
mkdir -p "$2"
out="$(cd "$2" && pwd)"
cd "$here/../../.."
# shellcheck source=desktop/release/common.sh
. desktop/release/common.sh

# The machine field of the PE header of a file: 8664 for x86-64. Fails for a file that is not a PE file.
pe_machine() {
  local offset
  [ "$(head -c 2 "$1")" = MZ ] || return 1
  offset="$(od -An -t u4 -j 60 -N 4 "$1" | tr -d ' \n')"
  [ -n "$offset" ] && [ "$(od -An -t x1 -j "$offset" -N 4 "$1" | tr -d ' \n')" = 50450000 ] || return 1
  od -An -t x1 -j "$((offset + 4))" -N 2 "$1" | awk '{ printf "%s%s", $2, $1 }'
}

icon=desktop/packaging/agency-desktop.ico
[ -f "$binary" ] || die "$binary is not a file"
[ -f "$icon" ] || die "$icon is missing: the app's icon is the installer's and the Start menu entry's"
[ "$(pe_machine "$binary" || true)" = 8664 ] || die "$binary is not an x86-64 Windows executable"

version="$(package_version "$release")"
[[ "$(workspace_version)" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+) ]] || die "the version of desktop/Cargo.toml does not start with three numbers"
numeric="${BASH_REMATCH[1]}.${BASH_REMATCH[2]}.${BASH_REMATCH[3]}.0"
name="agency-desktop-$version-x64-setup"

iscc="${ISCC:-}"
[ -n "$iscc" ] || iscc="$(command -v iscc || command -v ISCC || true)"
[ -n "$iscc" ] || iscc="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
[ -x "$iscc" ] || die "Inno Setup's compiler (ISCC.exe) is not at $iscc: name it in ISCC"

# Git Bash turns an argument that starts with / into a path, which is what ISCC's switches look like.
winpath() { if command -v cygpath >/dev/null; then cygpath -w "$1"; else printf '%s\n' "$1"; fi; }
rm -f "$out/$name.exe"
MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' "$iscc" /Qp \
  "/DAppVersion=$version" "/DNumericVersion=$numeric" "/DSourceExe=$(winpath "$binary")" "/DIconFile=$(winpath "$PWD/$icon")" \
  "/DOutputDir=$(winpath "$out")" "/DOutputName=$name" "$(winpath "$here/agency-desktop.iss")"
[ -s "$out/$name.exe" ] || die "the compiler made no $out/$name.exe"
echo "Wrote $out/$name.exe"
