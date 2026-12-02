#!/usr/bin/env bash
# Tests android/release/play-publish.sh against a fake curl: what it asks Play for, in which order, what it does when
# Play refuses a step, and that the token is never on a command line or in the log.
#
#   android/release/test/play.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
script="$here/../play-publish.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
lacks() { case "$3" in *"$2"*) fail "$1: the output holds '$2': $3" ;; esac; }

printf 'AAB' > "$work/app.aab"
token='ya29.TOKEN-NOT-FOR-LOGS'
mkdir -p "$work/bin"
cp "$here/play-fakes/curl" "$work/bin/curl"

run() { # run <mode> [arguments after the AAB]
  local mode="$1"
  shift
  [ $# -gt 0 ] || set -- io.example.app 1.2.3 completed
  rm -rf "$work/state"
  mkdir -p "$work/state"
  set +e
  output="$(env PATH="$work/bin:$PATH" FAKE_MODE="$mode" FAKE_STATE="$work/state" PLAY_ACCESS_TOKEN="$token" \
    PLAY_API=https://play.example "$script" "$work/app.aab" "$@" 2>&1)"
  status=$?
  set -e
  calls="$(cat "$work/state/calls" 2> /dev/null || true)"
}

run ok
expect "a healthy publish passes" "$status" 0
mentions "it says what was published" "Release 1.2.3 (version code 7) is on the internal track as completed" "$output"
expect "it makes exactly these calls, in this order" "$calls" "POST androidpublisher/v3/applications/io.example.app/edits {}
POST upload/androidpublisher/v3/applications/io.example.app/edits/edit42/bundles?uploadType=media <binary>
PUT androidpublisher/v3/applications/io.example.app/edits/edit42/tracks/internal {\"track\":\"internal\",\"releases\":[{\"name\":\"1.2.3\",\"versionCodes\":[\"7\"],\"status\":\"completed\"}]}
POST androidpublisher/v3/applications/io.example.app/edits/edit42:validate {}
POST androidpublisher/v3/applications/io.example.app/edits/edit42:commit {}"
expect "the token goes in the header file" "$(cat "$work/state/last-headers" 2> /dev/null)" "Authorization: Bearer $token"
lacks "the token is not in the log of calls" "$token" "$calls"
lacks "the token is not in the output" "$token" "$output"

run ok io.example.app 1.2.3 draft
mentions "a draft says so" "as draft" "$output"
mentions "a draft is asked for as a draft" '"status":"draft"' "$calls"

refused() { # refused <mode> <what the output says> <the last call that must be made> <calls that must not be made>
  run "$1"
  expect "mode $1 fails the publish" "$status" 1
  mentions "mode $1 says what Play said" "$2" "$output"
  lacks "mode $1 does not print the token" "$token" "$output"
  case "$calls" in *"$3") ;; *) fail "mode $1: the last call is not '$3': $calls" ;; esac
  [ -z "$4" ] || lacks "mode $1 makes no call after the refusal" "$4" "$calls"
}
refused insertfail "opening an edit: The caller does not have permission" "edits {}" "bundles"
refused uploadfail "uploading the bundle: Package not found" "edit42" "tracks"
refused trackfail "setting the internal track: Only releases with status draft" "edit42" "validate"
refused validatefail "validating the edit: Version code 7 has already been used" "edit42" ":commit"
refused commitfail "committing the edit: Changes cannot be sent for review" "edit42" ""
refused noedit "Play answered with no edit id" "edits {}" "bundles"
refused nocode "Play answered with no version code" "edit42" "tracks"
refused commitother "Play answered with edit 'other', not 'edit42'" "edit42" ""
for mode in uploadfail trackfail validatefail commitfail nocode; do
  run "$mode"
  case "$calls" in *"DELETE androidpublisher/v3/applications/io.example.app/edits/edit42"*) ;; *) fail "mode $mode deletes the edit it opened: $calls" ;; esac
done
run insertfail
lacks "a failed insert has no edit to delete" DELETE "$calls"
run ok
lacks "a committed edit is not deleted" DELETE "$calls"

for bad in "io.example.app;x 1.2.3 completed" "io.example.app 1.2.3 production" "io.example.app 1/2 completed" "io.example.app 1.2.3"; do
  # shellcheck disable=SC2086
  run ok $bad
  expect "arguments '$bad' are refused" "$status" 2
  [ ! -s "$work/state/calls" ] || fail "arguments '$bad' call nothing"
done
set +e
env PATH="$work/bin:$PATH" FAKE_STATE="$work" PLAY_API=https://play.example "$script" "$work/app.aab" io.example.app 1.2.3 completed > /dev/null 2>&1
status=$?
set -e
expect "no token is refused" "$status" 1

# The AAB that goes to Play is the one that the signed SHA256SUMS lists, never one that is only in the download.
pick="$here/../pick-aab.sh"
hash="$(printf 'x' | sha256sum | cut -d' ' -f1)"
dl() { # dl <SHA256SUMS lines, one per argument>: a download directory in $work/dl
  rm -rf "$work/dl"
  mkdir -p "$work/dl"
  printf '%s\n' "$@" > "$work/dl/SHA256SUMS"
}
picked() { # picked <what the output says>: runs the script on the download
  set +e
  output="$("$pick" "$work/dl" 2>&1)"
  status=$?
  set -e
}
dl "$hash  agency-android-1.2.3.apk" "$hash  agency-android-1.2.3.aab"
touch "$work/dl/agency-android-1.2.3.apk" "$work/dl/agency-android-1.2.3.aab"
picked
expect "the listed AAB is picked" "$status" 0
expect "and named" "$output" "agency-android-1.2.3.aab"
touch "$work/dl/agency-android-9.9.9.aab"
picked
expect "an AAB that SHA256SUMS does not list is refused" "$status" 1
mentions "it says how many there are" "the download holds 2 AABs" "$output"
dl "$hash  agency-android-1.2.3.apk"
touch "$work/dl/agency-android-1.2.3.apk" "$work/dl/agency-android-9.9.9.aab"
picked
expect "an AAB when SHA256SUMS lists none is refused" "$status" 1
mentions "it says none is listed" "lists 0 AABs" "$output"
dl "$hash  agency-android-1.2.3.aab" "$hash  agency-android-1.2.4.aab"
touch "$work/dl/agency-android-1.2.3.aab" "$work/dl/agency-android-1.2.4.aab"
picked
expect "two listed AABs are refused" "$status" 1
dl "$hash  agency-android-1.2.3.aab"
picked
expect "a listed AAB that the download lacks is refused" "$status" 1
mentions "it names the missing file" "which the download does not hold" "$output"
for bad in "../agency-android-1.2.3.aab" "x/agency-android-1.2.3.aab" "other.aab" "agency-android-1.2.aab"; do
  dl "$hash  $bad"
  mkdir -p "$work/dl/x"
  touch "$work/dl/$bad" 2> /dev/null || true
  picked
  expect "the name '$bad' is refused" "$status" 1
  mentions "'$bad' is not a bundle name" "is not the name of an Android release bundle" "$output"
done
rm -rf "$work/dl"
mkdir -p "$work/dl"
touch "$work/dl/agency-android-1.2.3.aab"
picked
expect "a download with no SHA256SUMS is refused" "$status" 1
mentions "it says that SHA256SUMS is missing" "no SHA256SUMS in the download" "$output"

# The owner's settings: every one of them is needed, and the one that is missing is named, never its value.
setup="$here/../check-play-setup.sh"
names="ANDROID_UPLOAD_KEYSTORE_BASE64 ANDROID_UPLOAD_KEYSTORE_PASSWORD ANDROID_UPLOAD_KEY_ALIAS ANDROID_UPLOAD_KEY_PASSWORD GCP_WORKLOAD_IDENTITY_PROVIDER GCP_SERVICE_ACCOUNT ANDROID_APPLICATION_ID"
for omit in $names; do
  args=()
  for name in $names; do [ "$name" = "$omit" ] || args+=("$name=value-of-$name"); done
  set +e
  output="$(env -i PATH="$PATH" "${args[@]}" "$setup" 2>&1)"
  status=$?
  set -e
  expect "setup without $omit fails" "$status" 1
  mentions "setup names $omit" "Not set: $omit"$'\n' "$output"
  lacks "setup prints no value" "value-of-" "$output"
done
args=()
for name in $names; do args+=("$name=value-of-$name"); done
output="$(env -i PATH="$PATH" "${args[@]}" "$setup" 2>&1)"
mentions "a repository with all the settings passes" "The Play publish is set up." "$output"
set +e
output="$(env -i PATH="$PATH" "$setup" 2>&1)"
status=$?
set -e
expect "no setting at all fails" "$status" 1
mentions "no setting at all names them all" "Not set: $names" "$output"
echo "play publish script: ok"
