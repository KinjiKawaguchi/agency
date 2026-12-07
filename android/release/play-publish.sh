#!/usr/bin/env bash
# Puts an AAB on the internal testing track of Google Play with the Play Developer API's edits: open an edit, upload
# the bundle, set the internal track's release to its version code, validate, commit. Nothing is live until the commit,
# and any failure before it deletes the edit again.
#
#   PLAY_ACCESS_TOKEN=... android/release/play-publish.sh <app.aab> <application id> <release name> <completed|draft>
#
# The status is 'draft' for an app that Play has not released yet (Play accepts only drafts there) and 'completed' for
# one that has. The token comes from the workflow's identity federation (docs/releasing.md); it is read from the
# environment and goes to curl through a header file, never into a command line or a log. PLAY_API names the API's
# host for the tests.
set -euo pipefail

[ $# -eq 4 ] || { echo "usage: $0 <app.aab> <application id> <release name> <completed|draft>" >&2; exit 2; }
aab="$1"
app_id="$2"
release_name="$3"
status="$4"
[ -f "$aab" ] || { echo "no AAB at $aab" >&2; exit 2; }
case "$app_id" in
  *[!A-Za-z0-9._]* | '') echo "not an application id: $app_id" >&2; exit 2 ;;
esac
case "$release_name" in
  *[!A-Za-z0-9._+-]* | '') echo "not a release name: $release_name" >&2; exit 2 ;;
esac
case "$status" in
  completed | draft) ;;
  *) echo "the status is completed or draft, not '$status'" >&2; exit 2 ;;
esac
: "${PLAY_ACCESS_TOKEN:?PLAY_ACCESS_TOKEN is not set}"

api="${PLAY_API:-https://androidpublisher.googleapis.com}"
track=internal
work="$(mktemp -d)"
edit=
cleanup() {
  if [[ -n "$edit" ]]; then
    curl -sS -X DELETE -H "@$work/headers" -o /dev/null "$api/androidpublisher/v3/applications/$app_id/edits/$edit" > /dev/null 2>&1 || true
  fi
  rm -rf "$work"
}
trap cleanup EXIT
umask 077
printf 'Authorization: Bearer %s\n' "$PLAY_ACCESS_TOKEN" > "$work/headers"

fail() {
  echo "PLAY PUBLISH FAILED: $*" >&2
  exit 1
}

# call <step> <curl arguments...>: the body of the answer is in $work/body.json, an error answer ends the run with what Play said.
call() {
  local step="$1"
  shift
  if ! curl -sS --fail-with-body -H "@$work/headers" -o "$work/body.json" "$@" 2> "$work/curl.err"; then
    fail "$step: $(jq -r '.error.message // empty' "$work/body.json" 2> /dev/null | sed -n 1p)$(head -c 300 "$work/curl.err")"
  fi
}

base="$api/androidpublisher/v3/applications/$app_id/edits"
call "opening an edit" -X POST -H 'Content-Type: application/json' --data '{}' "$base"
edit="$(jq -r '.id // empty' "$work/body.json")"
[[ -n "$edit" ]] || fail "opening an edit: Play answered with no edit id"

call "uploading the bundle" -X POST -H 'Content-Type: application/octet-stream' --data-binary "@$aab" \
  "$api/upload/androidpublisher/v3/applications/$app_id/edits/$edit/bundles?uploadType=media"
version_code="$(jq -r '.versionCode // empty' "$work/body.json")"
[[ "$version_code" =~ ^[1-9][0-9]*$ ]] || fail "uploading the bundle: Play answered with no version code"

jq -nc --arg track "$track" --arg name "$release_name" --arg code "$version_code" --arg status "$status" \
  '{track: $track, releases: [{name: $name, versionCodes: [$code], status: $status}]}' > "$work/track.json"
call "setting the $track track" -X PUT -H 'Content-Type: application/json' --data "@$work/track.json" "$base/$edit/tracks/$track"
call "validating the edit" -X POST -H 'Content-Type: application/json' --data '{}' "$base/$edit:validate"
call "committing the edit" -X POST -H 'Content-Type: application/json' --data '{}' "$base/$edit:commit"
committed="$(jq -r '.id // empty' "$work/body.json")"
[[ "$committed" == "$edit" ]] || fail "committing the edit: Play answered with edit '$committed', not '$edit'"
edit=
echo "Release $release_name (version code $version_code) is on the $track track as $status."
