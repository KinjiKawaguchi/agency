#!/bin/bash
# Fails when a Linux binary needs a newer glibc than the release promises (docs/install.md names the version).
# The newest GLIBC symbol version the binary refers to is the oldest glibc that can run it.
#
#   scripts/release/glibc-floor.sh <binary> <oldest glibc the release promises, such as 2.34>
set -euo pipefail

usage() {
  echo "usage: $0 <binary> <oldest glibc the release promises>" >&2
  exit 2
}
[ $# -eq 2 ] || usage
binary="$1" promised="$2"
case "$promised" in [0-9]*.[0-9]*) ;; *) usage ;; esac
command -v readelf >/dev/null || { echo "readelf is required" >&2; exit 1; }

needed="$(readelf --version-info --wide "$binary" \
  | sed -n 's/.*GLIBC_\([0-9][0-9.]*\).*/\1/p' | sort -Vu | tail -n 1)"
[ -n "$needed" ] || { echo "$binary has no GLIBC version requirement" >&2; exit 1; }
newest="$(printf '%s\n%s\n' "$needed" "$promised" | sort -V | tail -n 1)"
if [ "$newest" != "$promised" ]; then
  echo "$binary needs glibc $needed, newer than the glibc $promised that the release promises (docs/install.md)" >&2
  exit 1
fi
echo "glibc floor: ok ($binary needs glibc $needed; the release promises $promised)"
