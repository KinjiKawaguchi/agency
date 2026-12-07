#!/bin/bash
# Drops the release snapshots that the policy no longer keeps (docs/releasing.md, "Keeping what the release wrote"):
# testdata/releases/ holds the newest minor release and the two minor releases before it, with every patch release's directory
# of those minors. A minor release is the `X.Y` of the `vX.Y.Z` directories, and "the two before it" are the next two that have a
# directory, so a minor release that was never kept is no gap to count. Whatever is older is removed whole, which
# scripts/check-vectors-append-only.sh takes without a line: it is the oldest directories, with at least three left. usage:
#
#   scripts/release/drop-old-snapshots.sh [<releases directory>]
#
# The directory defaults to testdata/releases/ of this repository. The names of what it removed are printed.
set -euo pipefail

kept_minors=3
directory="${1:-$(cd "$(dirname "$0")/../.." && pwd)/testdata/releases}"

# The names of the directories, one on each line (no `find -printf`: BSD find on macOS has none).
names() {
  local path
  for path in "$directory"/*/; do
    [ -d "$path" ] && basename "$path"
  done
  return 0
}

# `X.Y` of each release directory, newest first by number (v0.10.0 is newer than v0.9.0).
minors="$(names | sed -n 's/^v\([0-9][0-9]*\)\.\([0-9][0-9]*\)\.[0-9][0-9]*$/\1.\2/p' | sort -u -t. -k1,1nr -k2,2nr)"
keep="$(sed -n "1,${kept_minors}p" <<<"$minors")"

names | while IFS= read -r name; do
  minor="$(sed -n 's/^v\([0-9][0-9]*\.[0-9][0-9]*\)\.[0-9][0-9]*$/\1/p' <<<"$name")"
  [ -n "$minor" ] || continue
  grep -qxF -- "$minor" <<<"$keep" && continue
  rm -rf -- "${directory:?}/$name"
  echo "dropped $name"
done
