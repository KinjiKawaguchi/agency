#!/bin/bash
# Shared by the desktop packaging scripts (sourced, not run): where the app's version and its packaging files are, and
# what a build is called. Run from the repository root.

# A failure inside $(...) must stop the caller: without this, die in a function whose output is captured only ends the
# capture, and the script goes on with an empty value.
shopt -s inherit_errexit

app=agency-desktop
packaging=desktop/packaging
crate_manifest=desktop/crates/$app/Cargo.toml

die() {
  echo "$*" >&2
  exit 1
}

# The version of the desktop workspace, which release-please keeps (desktop/Cargo.toml, [workspace.package]).
workspace_version() {
  local version
  version="$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^version = "\(.*\)"$/\1/p;}' desktop/Cargo.toml | sed -n 1p)"
  [ -n "$version" ] || die "desktop/Cargo.toml has no [workspace.package] version"
  printf '%s\n' "$version"
}

# A field of the app crate's [package] table that the packages copy (description, homepage).
crate_field() {
  local value
  value="$(sed -n '/^\[package\]/,/^\[/{s/^'"$1"' = "\(.*\)"$/\1/p;}' "$crate_manifest" | sed -n 1p)"
  [ -n "$value" ] || die "$crate_manifest has no $1 in [package]"
  printf '%s\n' "$value"
}

# The version a package carries. A release needs the tag desktop-v<version> at HEAD (other tags on the commit are
# no matter); a build that is not of a release carries the short commit, which sorts after that release.
package_version() { # package_version <release 0|1>
  local version
  version="$(workspace_version)" || exit 1
  if [ "$1" -eq 1 ]; then
    grep -Fxq -- "desktop-v$version" <<<"$(git tag --points-at HEAD)" || die "HEAD is not at the tag desktop-v$version"
    printf '%s\n' "$version"
  else
    printf '%s+git%s\n' "$version" "$(git rev-parse --short=7 HEAD)"
  fi
}

# Reads the common arguments: <binary> <output directory> [--release]. Sets binary, out and release, which the scripts that
# source this file read.
# shellcheck disable=SC2034
parse_packaging_args() {
  [ $# -ge 2 ] && [ $# -le 3 ] || return 2
  binary="$1" out="$2" release=0
  if [ $# -eq 3 ]; then [ "$3" = "--release" ] || return 2; release=1; fi
  [ -x "$binary" ] || die "$binary is not an executable file"
  command -v readelf >/dev/null || die "readelf is required"
  case "$(LC_ALL=C readelf --file-header "$binary" | sed -n 's/^  Machine: *//p')" in
    "Advanced Micro Devices X86-64") ;;
    *) die "$binary is not an x86_64 Linux executable" ;;
  esac
}

# The files every Linux package carries from desktop/packaging.
require_packaging_files() {
  local file
  for file in "$app.desktop" "$app.svg" "$app-256.png" README.md; do
    [ -f "$packaging/$file" ] || die "$packaging/$file is missing"
  done
  grep -qx "Exec=$app" "$packaging/$app.desktop" || die "$packaging/$app.desktop does not have Exec=$app"
  grep -qx "Icon=$app" "$packaging/$app.desktop" || die "$packaging/$app.desktop does not have Icon=$app"
}
