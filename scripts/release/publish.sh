#!/usr/bin/env bash
# Publishes the draft of a node release once every file that a release holds is attached to it. The release stays a draft
# (seen only by people who can write to the repository) while the builds are made and attached, so nobody downloads files
# of a release that is still being made, and a published release is complete and never given a file afterwards.
#
#   GH_REPO=<owner>/<repo> GH_TOKEN=... scripts/release/publish.sh <tag>
#
# Refuses (and publishes nothing) when the release is not a draft, or when a file is missing; it names the missing files.
set -euo pipefail

[ $# -eq 1 ] && [[ "$1" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] && [ -n "${GH_REPO:-}" ] || { echo "usage: GH_REPO=<owner>/<repo> $0 v<major>.<minor>.<patch>" >&2; exit 2; }
tag="$1"
version="${tag#v}"
fail() {
  echo "NOT PUBLISHED: $*" >&2
  exit 1
}

# The release of the tag, from the list of the repository's releases: a draft is in it for a token that can write, and is
# not found by its tag. The tag was checked above, so it is safe in the filter.
mapfile -t release < <(gh api "repos/$GH_REPO/releases?per_page=100" \
  --jq ".[] | select(.tag_name == \"$tag\") | .id, .draft, (.assets | map(.name) | .[])")
[ "${#release[@]}" -ge 2 ] || fail "there is no release for $tag among the repository's newest releases"
id="${release[0]}" is_draft="${release[1]}"
[[ "$id" =~ ^[0-9]+$ ]] || fail "the release of $tag has no id: '$id'"
[ "$is_draft" = true ] || fail "the release $tag is not a draft: a published release gets no file and is not published again"
attached=("${release[@]:2}")

expected=(
  "agency-$version-linux-x86_64.tar.gz" "agency-$version-linux-x86_64.tar.gz.sha256"
  "agency-$version-linux-arm64.tar.gz" "agency-$version-linux-arm64.tar.gz.sha256"
  "agency-$version-macos-arm64.tar.gz" "agency-$version-macos-arm64.tar.gz.sha256"
  "agency_${version}_amd64.deb" "agency_${version}_amd64.deb.sha256"
  "agency_${version}_arm64.deb" "agency_${version}_arm64.deb.sha256"
  "agency-$version-sbom-rust.cdx.json" "agency-$version-sbom-web.cdx.json"
  SHA256SUMS SHA256SUMS.sigstore.json
)
missing=()
for name in "${expected[@]}"; do
  found=0
  for have in "${attached[@]}"; do
    [ "$have" != "$name" ] || found=1
  done
  [ "$found" -eq 1 ] || missing+=("$name")
done
[ "${#missing[@]}" -eq 0 ] || fail "the release $tag lacks ${#missing[@]} of its files: ${missing[*]}"

gh api --method PATCH "repos/$GH_REPO/releases/$id" -F draft=false -f make_latest=true --silent
echo "published $tag with ${#attached[@]} files"
