#!/usr/bin/env bash
# Tests scripts/release/attach.sh against a stand-in for gh: the files go to the draft by its id, a file of the same name is replaced, and
# a published release, two releases of a tag, a directory with a file more or fewer, or a release published half way get nothing more.
#
#   scripts/test/release-attach.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
script="$PWD/scripts/release/attach.sh"
fakes="$PWD/scripts/test/attach-fakes"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
# shellcheck source=scripts/release/names.sh
. "$PWD/scripts/release/names.sh"

dist() { # dist <version> [file to leave out] [file to add]: a directory of what a release holds
  rm -rf "$work/dist"; mkdir -p "$work/dist"
  while IFS= read -r name; do
    [ "$name" = "${2:-}" ] || echo "$name" > "$work/dist/$name"
  done < <(release_file_names "$1")
  [ -z "${3:-}" ] || echo extra > "$work/dist/$3"
}
release_json() { # release_json <tag> <id> <draft> [asset names]: one release as the API lists it, an asset has the id 1000 and its place
  local tag="$1" id="$2" draft="$3"
  shift 3
  printf '%s\n' "$@" | jq -Rn --arg tag "$tag" --argjson id "$id" --argjson draft "$draft" '[inputs | select(. != "")] | {tag_name: $tag, id: $id, draft: $draft, assets: to_entries | map({id: (.key + 1000), name: .value, state: "uploaded"})}'
}
run() { # run <tag> <releases json> [publish after] [second page]: sets status, output and calls
  rm -rf "$work/state"; mkdir -p "$work/state"
  set +e
  output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_RELEASES="$2" FAKE_PUBLISH_AFTER="${3:-}" FAKE_RELEASES_PAGE2="${4:-[]}" GH_REPO=acme/app "$script" "$1" "$work/dist" 2>&1)"
  status=$?
  set -e
  calls="$(cat "$work/state/calls" 2> /dev/null || true)"
  uploads="$(grep -c 'uploads.github.com' <<< "$calls" || true)"
  deletes="$(grep -c 'DELETE' <<< "$calls" || true)"
}
list() { jq -s '.'; }

dist 1.2.3
run v1.2.3 "$(release_json v1.2.3 77 true | list)"
expect "every file goes to a draft" "$status" 0
expect "14 files are uploaded" "$uploads" 14
expect "nothing is deleted from an empty draft" "$deletes" 0
mentions "to the release by its id, not by its tag" "https://uploads.github.com/repos/acme/app/releases/77/assets?name=SHA256SUMS" "$calls"
mentions "as a binary" "-H Content-Type: application/octet-stream --input $work/dist/SHA256SUMS" "$calls"
mentions "and it says what it did" "attached 14 files to v1.2.3" "$output"
expect "the release is read again before each file" "$(grep -c 'releases/77 --jq .draft' <<< "$calls")" 14

run v1.2.3 "$(release_json v1.2.3 77 true SHA256SUMS agency-1.2.3-sbom-web.cdx.json | list)"
expect "a draft that holds files of an earlier run is given them again" "$status" 0
expect "each replaced file is deleted by its asset id, once" "$deletes" 2
mentions "the first by its id" "api --method DELETE repos/acme/app/releases/assets/1000 --silent" "$calls"
mentions "the second by its id" "api --method DELETE repos/acme/app/releases/assets/1001 --silent" "$calls"

run v1.2.3 "$(release_json v1.2.3 77 true SHA256SUMS | jq '.assets[0].state = "starter"' | list)"
expect "a file whose upload was cut off is replaced like any other of the same name" "$status" 0
expect "it is deleted by its id" "$deletes" 1
mentions "that id" "releases/assets/1000 --silent" "$calls"

run v1.2.3 "$(printf '%s\n%s' "$(release_json v1.2.2 70 false)" "$(release_json v1.2.3 77 true)" | list)"
expect "the release of the tag is found among others" "$status" 0
mentions "and it is the one that gets the files" "releases/77/assets" "$calls"

run v1.2.3 "$(release_json v1.2.3 77 false | list)"
expect "a published release is refused" "$status" 1
expect "and gets no file" "$uploads" 0
mentions "and is said not to be a draft" "not a draft" "$output"

run v1.2.3 "$(printf '%s\n%s' "$(release_json v1.2.3 77 true)" "$(release_json v1.2.3 78 true)" | list)"
expect "two releases of a tag are refused" "$status" 1
expect "and neither gets a file" "$uploads" 0
mentions "and it says why" "2 releases have the tag v1.2.3" "$output"

run v1.2.4 "$(release_json v1.2.3 77 true | list)"
expect "a tag with no release is refused" "$status" 1
expect "and nothing is uploaded" "$uploads" 0

run v1.2.3 "$(release_json v1.2.3 77 true | sed 's/"id": 77/"id": "x; rm"/' | list)"
expect "a release whose id is not a number is refused" "$status" 1
expect "and nothing is uploaded" "$uploads" 0

dist 1.2.3 SHA256SUMS.sigstore.json
run v1.2.3 "$(release_json v1.2.3 77 true | list)"
expect "a directory without a file of the release is refused" "$status" 1
expect "before anything is uploaded" "$uploads" 0
mentions "and the file is named" "lacks 1 of the files of v1.2.3: SHA256SUMS.sigstore.json" "$output"
dist 1.2.3 "" stray.txt
run v1.2.3 "$(release_json v1.2.3 77 true | list)"
expect "a directory with a file that a release does not hold is refused" "$status" 1
expect "before anything is uploaded" "$uploads" 0
mentions "and the file is named" "holds 1 files that a release does not: stray.txt" "$output"
dist 1.2.2
run v1.2.3 "$(release_json v1.2.3 77 true | list)"
expect "files of another version are refused" "$status" 1

dist 1.2.3
run v1.2.3 "$(release_json v1.2.3 77 true | list)" 5
expect "a release that is published while its files go up is refused" "$status" 1
expect "after the files that went up before it" "$uploads" 5
mentions "and the run says which file stopped it" "was published while its files were attached" "$output"

for bad in 1.2.3 v1.2 v1.2.3-rc.1 desktop-v1.2.3 "v1.2.3 "; do
  run "$bad" "$(release_json v1.2.3 77 true | list)"
  expect "the tag '$bad' is a usage error" "$status" 2
done
set +e
output="$(env PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_RELEASES="[]" "$script" v1.2.3 "$work/dist" 2>&1)"
status=$?
set -e
expect "no repository is a usage error" "$status" 2
# Exactly one release of the tag, on every page of the list: a published release of the tag past the first page is still a second one.
dist 1.2.3
run v1.2.3 "$(release_json v1.2.3 77 true | list)" "" "$(release_json v1.2.3 60 false | list)"
expect "a second release of the tag on the second page is refused" "$status" 1
expect "and neither gets a file" "$uploads" 0
expect "and nothing is deleted" "$deletes" 0
run v1.2.3 "[]" "" "$(release_json v1.2.3 77 true | list)"
expect "the draft of the tag on the second page is found" "$status" 0

# docs/releasing.md says what the run refuses before it attaches, as the workflow and this script do it.
doc="$(tr '\n' ' ' < docs/releasing.md)"
for refusal in "a tag that is not a node release's" "a run from another branch" "a release that is already published" \
  "a release it cannot look up" "a tag with no release or more than one (read on every page" \
  "lacks a file of the release or holds one more" "a release that is no longer a draft, which it reads again before each file"; do
  case "$doc" in *"$refusal"*) ;; *) fail "docs/releasing.md does not name the refusal: $refusal" ;; esac
done

echo "release-attach: ok"
