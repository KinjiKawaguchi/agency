#!/usr/bin/env bash
# Names the one AAB of a download whose SHA256SUMS has been verified: the AAB that the signed SHA256SUMS lists. A file
# of the download that the signature does not cover is never the one that goes to Play, so an AAB that was added to the
# artifact is refused, not published. Run it after `sha256sum --check`, which proves that the listed file is the signed one.
#
#   android/release/pick-aab.sh <directory>      prints the file name, e.g. agency-android-0.1.0.aab
set -euo pipefail

[ $# -eq 1 ] && [ -d "$1" ] || { echo "usage: $0 <directory>" >&2; exit 2; }
dir="$1"
fail() {
  echo "PICKING THE AAB FAILED: $*" >&2
  exit 1
}
[ -f "$dir/SHA256SUMS" ] || fail "no SHA256SUMS in the download"
mapfile -t listed < <(sed -n 's/^[0-9a-f]\{64\}  \(.*\.aab\)$/\1/p' "$dir/SHA256SUMS")
[[ "${#listed[@]}" -eq 1 ]] || fail "SHA256SUMS lists ${#listed[@]} AABs, not one"
name="${listed[0]}"
[[ "$name" =~ ^agency-android-[0-9]+\.[0-9]+\.[0-9]+\.aab$ ]] || fail "'$name' is not the name of an Android release bundle"
[ -f "$dir/$name" ] || fail "SHA256SUMS lists $name, which the download does not hold"
mapfile -t found < <(find "$dir" -name '*.aab')
[[ "${#found[@]}" -eq 1 ]] || fail "the download holds ${#found[@]} AABs, and SHA256SUMS lists one: ${found[*]}"
echo "$name"
