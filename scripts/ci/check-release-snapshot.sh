#!/usr/bin/env bash
# Fails when the newest release of the node has no kept data (docs/releasing.md, "Keeping what the release wrote"):
# `testdata/releases/<tag>/` is what a later build is tested on reading, and a release whose snapshot was never
# made leaves that test blind to what the release wrote. Making the snapshot is a step after the tag, so
# nothing stops a release that skips it: this is what says so.
#
#   scripts/ci/check-release-snapshot.sh [repository root]
#
# The node's tags are `vX.Y.Z`; a tag of another artifact (`apple-v...`) or a pre-release is not one. The newest is
# the highest by number, so v0.10.0 is newer than v0.9.0. A repository with no such tag passes.
set -euo pipefail
root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"

newest="$(git -C "$root" tag --list 'v[0-9]*' | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -V | tail -n 1 || true)"
if [ -z "$newest" ]; then
  echo "No release tag, so no snapshot is due."
  exit 0
fi

failures=0
for part in data client; do
  if [ ! -d "$root/testdata/releases/$newest/$part" ]; then
    echo "testdata/releases/$newest/$part does not exist: what release $newest wrote and answered is not kept." >&2
    failures=$((failures + 1))
  fi
done
if [ "$failures" -gt 0 ]; then
  echo "Keep it, in a pull request of its own (docs/releasing.md, step 8): scripts/release/snapshot-data.sh $newest" >&2
  exit 1
fi
echo "The newest release, $newest, has its data and answers kept."
