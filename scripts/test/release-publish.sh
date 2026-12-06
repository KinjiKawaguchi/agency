#!/usr/bin/env bash
# Tests scripts/release/publish.sh against a stand-in for gh: a draft that holds every file of a release is published, and
# a release that is not a draft, one that lacks a file, one of another tag, or none at all is refused and nothing is changed.
#
#   scripts/test/release-publish.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
script="$PWD/scripts/release/publish.sh"
fakes="$PWD/scripts/test/publish-fakes"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }

names() { # names <version>: the files of a complete release
  local v="$1"
  printf '%s\n' "agency-$v-linux-x86_64.tar.gz" "agency-$v-linux-x86_64.tar.gz.sha256" "agency-$v-linux-arm64.tar.gz" "agency-$v-linux-arm64.tar.gz.sha256" \
    "agency-$v-macos-arm64.tar.gz" "agency-$v-macos-arm64.tar.gz.sha256" "agency_${v}_amd64.deb" "agency_${v}_amd64.deb.sha256" \
    "agency_${v}_arm64.deb" "agency_${v}_arm64.deb.sha256" "agency-$v-sbom-rust.cdx.json" "agency-$v-sbom-web.cdx.json" SHA256SUMS SHA256SUMS.sigstore.json
}
release_json() { # release_json <tag> <id> <draft> [names on stdin]: one release as the API lists it
  jq -Rn --arg tag "$1" --argjson id "$2" --argjson draft "$3" '[inputs] | {tag_name: $tag, id: $id, draft: $draft, assets: map({name: .})}'
}
run() { # run <tag> <releases json>: sets status and output
  rm -rf "$work/state"; mkdir -p "$work/state"
  set +e
  output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_RELEASES="$2" GH_REPO=acme/app "$script" "$1" 2>&1)"
  status=$?
  set -e
  patches="$(cat "$work/state/patches" 2> /dev/null || true)"
}
list() { jq -s '.' ; } # list <releases on stdin>

complete="$(names 1.2.3 | release_json v1.2.3 77 true)"
run v1.2.3 "$(printf '%s' "$complete" | list)"
expect "a draft with every file is published" "$status" 0
expect "by its id, as a release that is not a draft, and the latest" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=true --silent"
mentions "and says what it did" "published v1.2.3 with 14 files" "$output"

run v1.2.3 "$(printf '%s\n%s' "$(names 1.2.2 | release_json v1.2.2 70 false)" "$complete" | list)"
expect "the release of the tag is found among others" "$status" 0
expect "and it is the one that is published" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=true --silent"

while IFS= read -r dropped; do
  run v1.2.3 "$(names 1.2.3 | grep -vxF "$dropped" | release_json v1.2.3 77 true | list)"
  expect "a draft without $dropped is refused" "$status" 1
  [ -z "$patches" ] || fail "a release without $dropped was published"
  mentions "and the missing file is named" "lacks 1 of its files: $dropped" "$output"
done < <(names 1.2.3)
run v1.2.3 "$(names 1.2.3 | grep -vE 'macos|SHA256SUMS' | release_json v1.2.3 77 true | list)"
mentions "every missing file is named" "agency-1.2.3-macos-arm64.tar.gz" "$output"

run v1.2.3 "$(names 1.2.2 | release_json v1.2.3 77 true | list)"
expect "files of another version are not the release's files" "$status" 1
run v1.2.3 "$(names 1.2.3 | release_json v1.2.3 77 false | list)"
expect "a release that is published is refused" "$status" 1
[ -z "$patches" ] || fail "a published release was patched"
mentions "and is said not to be a draft" "not a draft" "$output"
run v1.2.3 "$(printf '%s' "$complete" | sed 's/"id": 77/"id": "x; rm"/' | list)"
expect "a release whose id is not a number is refused" "$status" 1
[ -z "$patches" ] || fail "a release with no numeric id was patched"
run v1.2.4 "$(printf '%s' "$complete" | list)"
expect "a tag with no release is refused" "$status" 1
mentions "and says so" "no release for v1.2.4" "$output"
run v1.2.3 "[]"
expect "no release at all is refused" "$status" 1
for bad in 1.2.3 v1.2 v1.2.3-rc.1 desktop-v1.2.3 "v1.2.3 "; do
  run "$bad" "$(printf '%s' "$complete" | list)"
  expect "the tag '$bad' is a usage error" "$status" 2
done
set +e
output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_RELEASES="$(printf '%s' "$complete" | list)" "$script" v1.2.3 2>&1)"
status=$?
set -e
expect "no repository is a usage error" "$status" 2
echo "release-publish: ok"
