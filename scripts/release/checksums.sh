#!/bin/bash
# Writes SHA256SUMS: the SHA-256 of every file of a release directory, in the format `sha256sum --check`
# reads. The release workflow signs this file, so that one signature covers every build and every list of
# materials in the release.
#
#   scripts/release/checksums.sh <directory> [<tag>]
#
# With a tag (`v<major>.<minor>.<patch>`) the first line is `# agency release <tag>`, so that the signature
# also says which release the list was made for: a signed list of an older release put beside the files of a
# newer one is found by comparing that line with the version downloaded (docs/install.md, docs/releasing.md).
# A line that starts with `#` is a comment to `sha256sum --check` and to `shasum -c`.
#
# The per-file `.sha256` files and an earlier SHA256SUMS (and its signature) are left out.
set -euo pipefail

[ $# -ge 1 ] && [ $# -le 2 ] && [ -d "$1" ] || { echo "usage: $0 <directory> [<tag>]" >&2; exit 2; }
tag="${2:-}"
if [ -n "$tag" ] && [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "the tag of a node release is v<major>.<minor>.<patch>, not '$tag'" >&2
  exit 2
fi
cd "$1"
files="$(find . -maxdepth 1 -type f ! -name 'SHA256SUMS*' ! -name '*.sha256' -printf '%f\n' | LC_ALL=C sort)"
[ -n "$files" ] || { echo "no files to sum in $1" >&2; exit 1; }
{
  [ -z "$tag" ] || printf '# agency release %s\n' "$tag"
  printf '%s\n' "$files" | xargs -d '\n' sha256sum
} > SHA256SUMS
echo "Wrote $1/SHA256SUMS ($(grep -c '^[0-9a-f]\{64\}  ' SHA256SUMS) files)"
