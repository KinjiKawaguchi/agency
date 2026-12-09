#!/usr/bin/env bash
# Publishes the draft of a node release once every file that a release holds is attached to it. The release stays a draft
# (seen only by people who can write to the repository) while the builds are made and attached, so nobody downloads files
# of a release that is still being made, and a published release is complete and never given a file afterwards.
#
#   GH_REPO=<owner>/<repo> GH_TOKEN=... scripts/release/publish.sh <tag>
#
# Refuses (and publishes nothing) when the release is not a draft, when the tag has more than one release, when a file is missing (it names
# them), or when the release holds a file that a release does not, in whatever state its upload is. The Latest mark is never taken from a
# newer release: when a published node release has a higher version, this one is published with make_latest=false; otherwise the
# repository's own rule decides (make_latest=legacy), never a mark by force.
set -euo pipefail
here="$(dirname "${BASH_SOURCE[0]}")"
# shellcheck source=scripts/release/names.sh
. "$here/names.sh"
# shellcheck source=scripts/release/of-tag.sh
. "$here/of-tag.sh"

[ $# -eq 1 ] && [[ "$1" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] && [ -n "${GH_REPO:-}" ] || { echo "usage: GH_REPO=<owner>/<repo> $0 v<major>.<minor>.<patch>" >&2; exit 2; }
tag="$1"
version="${tag#v}"
fail() {
  echo "NOT PUBLISHED: $*" >&2
  exit 1
}

# The only release of the tag (of-tag.sh).
release_of_tag "$tag" || fail "nothing was changed"
id="$release_id"
[ "$release_is_draft" = true ] || fail "the release $tag is not a draft: a published release gets no file and is not published again"
# A file counts only when it is uploaded: one that an upload left half way is not the file.
attached=()
for index in "${!asset_names[@]}"; do
  [ "${asset_states[$index]}" != uploaded ] || attached+=("${asset_names[$index]}")
done

mapfile -t expected < <(release_file_names "$version")
missing=() extra=()
for name in "${expected[@]}"; do
  is_in "$name" "${attached[@]}" || missing+=("$name")
done
# Every file of the release, an upload cut off half way included: a file that is not one a release holds is never published with it.
for have in "${asset_names[@]}"; do
  is_in "$have" "${expected[@]}" || extra+=("$have")
done
[ "${#missing[@]}" -eq 0 ] || fail "the release $tag lacks ${#missing[@]} of its files: ${missing[*]}"
[ "${#extra[@]}" -eq 0 ] || fail "the release $tag holds ${#extra[@]} files that a release does not: ${extra[*]}"

# The published node releases (v<major>.<minor>.<patch>, not a draft, not a prerelease), on every page: the other apps' releases have tags of
# their own and are not compared.
mapfile -t published < <(gh api --paginate "repos/$GH_REPO/releases?per_page=100" \
  --jq '.[] | select(.draft == false and (.prerelease | not)) | .tag_name | select(test("^v[0-9]+\\.[0-9]+\\.[0-9]+$"))')
latest=legacy
newest="$(printf '%s\n' "$tag" "${published[@]}" | LC_ALL=C sort -t . -k 1.2,1n -k 2,2n -k 3,3n | tail -n 1)"
[ "$newest" = "$tag" ] || latest=false
gh api --method PATCH "repos/$GH_REPO/releases/$id" -F draft=false -f make_latest="$latest" --silent
echo "published $tag with ${#attached[@]} files (make_latest=$latest)"
