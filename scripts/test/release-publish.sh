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
  jq -Rn --arg tag "$1" --argjson id "$2" --argjson draft "$3" '[inputs] | {tag_name: $tag, id: $id, draft: $draft, assets: to_entries | map({id: (.key + 1000), name: .value, state: "uploaded"})}'
}
run() { # run <tag> <releases json> [second page]: sets status and output
  rm -rf "$work/state"; mkdir -p "$work/state"
  set +e
  output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_RELEASES="$2" FAKE_RELEASES_PAGE2="${3:-[]}" GH_REPO=acme/app "$script" "$1" 2>&1)"
  status=$?
  set -e
  patches="$(cat "$work/state/patches" 2> /dev/null || true)"
}
list() { jq -s '.' ; } # list <releases on stdin>

complete="$(names 1.2.3 | release_json v1.2.3 77 true)"
run v1.2.3 "$(printf '%s' "$complete" | list)"
expect "a draft with every file is published" "$status" 0
expect "by its id, as a release that is not a draft, and not made the latest by force" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=legacy --silent"
mentions "and says what it did" "published v1.2.3 with 14 files" "$output"

run v1.2.3 "$(printf '%s\n%s' "$(names 1.2.2 | release_json v1.2.2 70 false)" "$complete" | list)"
expect "the release of the tag is found among others" "$status" 0
expect "and it is the one that is published" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=legacy --silent"

while IFS= read -r dropped; do
  run v1.2.3 "$(names 1.2.3 | grep -vxF "$dropped" | release_json v1.2.3 77 true | list)"
  expect "a draft without $dropped is refused" "$status" 1
  [ -z "$patches" ] || fail "a release without $dropped was published"
  mentions "and the missing file is named" "lacks 1 of its files: $dropped" "$output"
done < <(names 1.2.3)
run v1.2.3 "$(names 1.2.3 | grep -vE 'macos|SHA256SUMS' | release_json v1.2.3 77 true | list)"
mentions "every missing file is named" "agency-1.2.3-macos-arm64.tar.gz" "$output"

run v1.2.3 "$(printf '%s\n%s' "$complete" "$(names 1.2.3 | release_json v1.2.3 78 true)" | list)"
expect "two releases of one tag are refused" "$status" 1
[ -z "$patches" ] || fail "a tag with two releases was published"
mentions "and it says there are two" "2 releases have the tag v1.2.3" "$output"
run v1.2.3 "$(printf '%s\nstray.txt\n' "$(names 1.2.3)" | release_json v1.2.3 77 true | list)"
expect "a draft with a file that a release does not hold is refused" "$status" 1
[ -z "$patches" ] || fail "a release with a stray file was published"
mentions "and the file is named" "holds 1 files that a release does not: stray.txt" "$output"
run v1.2.3 "$(printf '%s' "$complete" | jq '.assets |= map(if .name == "SHA256SUMS" then .state = "starter" else . end)' | list)"
expect "a file whose upload was cut off does not count" "$status" 1
[ -z "$patches" ] || fail "a release with a half-uploaded file was published"
mentions "and it is named as missing" "lacks 1 of its files: SHA256SUMS" "$output"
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

# The Latest mark: a release is published as the latest only by the rule of the repository (make_latest=legacy) when no published node
# release is newer, and never by force; when one is, it is published with make_latest=false, whatever order GitHub would take.
newer="$(names 1.2.4 | release_json v1.2.4 80 false)"
run v1.2.3 "$(printf '%s\n%s' "$newer" "$complete" | list)"
expect "an older release published after a newer one is published" "$status" 0
expect "and does not take the latest from the newer one" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=false --silent"
run v1.2.3 "$(printf '%s\n%s' "$(names 1.10.0 | release_json v1.10.0 81 false)" "$complete" | list)"
expect "versions are compared as numbers, not as text" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=false --silent"
run v1.2.3 "$complete" "$(printf '%s' "$newer" | list)" && run v1.2.3 "$(printf '%s' "$complete" | list)" "$(printf '%s' "$newer" | list)"
expect "a newer release on the second page counts" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=false --silent"
for other in "$(names 1.2.4 | release_json v1.2.4 80 true)" "$(names 9.9.9 | release_json apple-v9.9.9 82 false)" \
  "$(names 1.2.4 | release_json v1.2.4 80 false | jq '.prerelease = true')" "$(names 9.9.9 | release_json v9.9.9-next 83 false)"; do
  run v1.2.3 "$(printf '%s\n%s' "$other" "$complete" | list)"
  expect "a newer draft, prerelease, other app's release or tag that is not a node release's leaves the latest to the repository's rule" "$patches" "api --method PATCH repos/acme/app/releases/77 -F draft=false -f make_latest=legacy --silent"
done

# Exactly one release of the tag, on every page of the list.
run v1.2.3 "$(printf '%s' "$complete" | list)" "$(names 1.2.3 | release_json v1.2.3 78 false | list)"
expect "a second release of the tag on the second page is refused" "$status" 1
[ -z "$patches" ] || fail "a tag with a second release on the second page was published"
mentions "and it says there are two" "2 releases have the tag v1.2.3" "$output"
run v1.2.3 "[]" "$(printf '%s' "$complete" | list)"
expect "the release of the tag on the second page is found" "$status" 0

# A file that is not one a release holds is refused whatever its state: an upload cut off half way is still on the release.
run v1.2.3 "$(printf '%s' "$complete" | jq '.assets += [{id: 2000, name: "stray.sh", state: "starter"}]' | list)"
expect "a draft with a half-uploaded file that a release does not hold is refused" "$status" 1
[ -z "$patches" ] || fail "a release with a half-uploaded stray file was published"
mentions "and the file is named" "holds 1 files that a release does not: stray.sh" "$output"

echo "release-publish: ok"
