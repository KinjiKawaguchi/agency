#!/usr/bin/env bash
# Attaches the files of a node release to its draft, by the release's id, and only while it is a draft.
#
#   GH_REPO=<owner>/<repo> GH_TOKEN=... scripts/release/attach.sh <tag> <directory>
#
# The directory holds exactly the files that a release holds (names.sh): a file more or fewer is refused before anything is uploaded.
# The release is read again before each file, and a release that is no longer a draft gets nothing more: a published release is given no
# file, however the run that attaches got there. A file of the same name that an earlier run attached is replaced (deleted, then
# uploaded). The tag must have exactly one release.
set -euo pipefail
here="$(dirname "${BASH_SOURCE[0]}")"
# shellcheck source=scripts/release/names.sh
. "$here/names.sh"
# shellcheck source=scripts/release/of-tag.sh
. "$here/of-tag.sh"

[ $# -eq 2 ] && [[ "$1" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] && [ -d "$2" ] && [ -n "${GH_REPO:-}" ] || { echo "usage: GH_REPO=<owner>/<repo> $0 v<major>.<minor>.<patch> <directory>" >&2; exit 2; }
tag="$1"
directory="$2"
version="${tag#v}"
fail() {
  echo "NOT ATTACHED: $*" >&2
  exit 1
}

release_of_tag "$tag" || fail "nothing was uploaded"
[ "$release_is_draft" = true ] || fail "the release $tag is not a draft: a published release is given no file"

mapfile -t expected < <(release_file_names "$version")
mapfile -t files < <(cd "$directory" && find . -maxdepth 1 -type f -printf '%f\n' | LC_ALL=C sort)
missing=() extra=()
for name in "${expected[@]}"; do
  is_in "$name" "${files[@]}" || missing+=("$name")
done
for name in "${files[@]}"; do
  is_in "$name" "${expected[@]}" || extra+=("$name")
done
[ "${#missing[@]}" -eq 0 ] || fail "$directory lacks ${#missing[@]} of the files of $tag: ${missing[*]}"
[ "${#extra[@]}" -eq 0 ] || fail "$directory holds ${#extra[@]} files that a release does not: ${extra[*]}"

for name in "${files[@]}"; do
  still_draft="$(gh api "repos/$GH_REPO/releases/$release_id" --jq .draft)"
  [ "$still_draft" = true ] || fail "the release $tag was published while its files were attached: $name and the files after it are not uploaded"
  for index in "${!asset_names[@]}"; do
    [ "${asset_names[$index]}" != "$name" ] || gh api --method DELETE "repos/$GH_REPO/releases/assets/${asset_ids[$index]}" --silent
  done
  gh api --method POST -H "Content-Type: application/octet-stream" --input "$directory/$name" "https://uploads.github.com/repos/$GH_REPO/releases/$release_id/assets?name=$name" --silent
done
echo "attached ${#files[@]} files to $tag"
