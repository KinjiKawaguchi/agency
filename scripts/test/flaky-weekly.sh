#!/bin/bash
# Tests scripts/ci/flaky-weekly.sh against a stand-in for gh that answers with the shape of GitHub's API.
# shellcheck disable=SC2016  # the backticks are Markdown, in text that is compared as it is
set -euo pipefail
cd "$(dirname "$0")/../.."
fakes="$PWD/scripts/test/flaky-fakes"
script="$PWD/scripts/ci/flaky-weekly.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }

FAKE_STATE="$work/state"; export FAKE_STATE
mkdir -p "$FAKE_STATE"
export GH_RETRY_PAUSE=0
run() { set +e; output="$(PATH="$fakes:$PATH" "$script" "$@" 2>&1)"; status=$?; set -e; }
day() { date -u -d "$1 days ago" +%FT12:00:00Z; }

# listed <name>: the list of a name, made from the reports given to it.
listed() {
  local name="$1"
  printf '{"total_count":1,"artifacts":[%s]}' "$(paste -sd, "$FAKE_STATE/entries-$name")" > "$FAKE_STATE/artifacts-$name.json"
}
# report <name> <id> <run> <branch> <created> <expired> <lines...>: an artifact of that name, with the lines as its file.
report() {
  local name="$1" id="$2" run="$3" branch="$4" created="$5" expired="$6"
  shift 6
  printf '{"id":%s,"name":"%s","expired":%s,"created_at":"%s","workflow_run":{"id":%s,"head_branch":"%s"}}\n' \
    "$id" "$name" "$expired" "$created" "$run" "$branch" >> "$FAKE_STATE/entries-$name"
  listed "$name"
  mkdir -p "$work/zip-$id"
  printf '%s\n' "$@" > "$work/zip-$id/$name.txt"
  (cd "$work/zip-$id" && zip -q -j "$FAKE_STATE/zip-$id.zip" "$name.txt")
}

# Reports of several parts and runs, on the first day of the week and today; one older than the week and one GitHub has let expire are not read.
report flaky-rust-1 101 11 feat/a "$(day 7)" false 'rust: alpha::first'
report flaky-rust-3 103 12 fix/b "$(day 3)" false 'rust: alpha::first' 'rust: beta::second'
report flaky-rust-3 104 13 main "$(day 0)" false 'rust: alpha::first'
report flaky-web-2 201 12 fix/b "$(day 3)" false 'web: src/a.test.tsx > suite > it'
report flaky-e2e-4 401 14 feat/c "$(day 1)" false 'e2e: chromium > desk.spec.ts > opens'
report flaky-macos 501 15 feat/d "$(day 2)" false 'macos: AgencyKitTests > a test'
report flaky-rust-2 102 16 old/branch "$(day 9)" false 'rust: too-old'
report flaky-web-1 199 17 gone/branch "$(day 1)" true 'web: expired'

run acme/app 265 --dry-run
expect "a dry run exits 0" "$status" 0
case "$output" in *"## Tests that passed only on a retry: $(date -u -d '7 days ago' +%F) to $(date -u +%F)"*) ;; *) fail "no heading: $output" ;; esac
case "$output" in *'| `rust: alpha::first` | 3 | feat/a, fix/b, main | the node team |'*) ;; *) fail "the rust test is not counted with its branches and owner: $output" ;; esac
case "$output" in *'| `rust: beta::second` | 1 | fix/b | the node team |'*) ;; *) fail "the second line of a report is not listed: $output" ;; esac
case "$output" in *'| `web: src/a.test.tsx > suite > it` | 1 | fix/b | the client team (web) |'*) ;; *) fail "the web test is not listed: $output" ;; esac
case "$output" in *'| `e2e: chromium > desk.spec.ts > opens` | 1 | feat/c | the client team (web) |'*) ;; *) fail "the e2e test is not listed: $output" ;; esac
case "$output" in *'| `macos: AgencyKitTests > a test` | 1 | feat/d | the lead |'*) ;; *) fail "the macOS test is not listed: $output" ;; esac
case "$output" in *"too-old"*|*"expired"*) fail "a report from before the week, or an expired one, was listed: $output" ;; esac
expect "the most frequent test comes first" "$(grep -m1 '^| `' <<<"$output" | cut -d'|' -f2)" ' `rust: alpha::first` '
expect "each name is asked for once" "$(sort "$FAKE_STATE/lists-asked" | tr '\n' ' ')" \
  "flaky-e2e-1 flaky-e2e-2 flaky-e2e-3 flaky-e2e-4 flaky-macos flaky-rust-1 flaky-rust-2 flaky-rust-3 flaky-rust-4 flaky-web-1 flaky-web-2 "
expect "only the reports of the week are downloaded" "$(sort -n "$FAKE_STATE/zips-asked" | tr '\n' ' ')" "101 103 104 201 401 501 "
[ ! -e "$FAKE_STATE/posted.md" ] || fail "a dry run posted a comment"

rm -f "$FAKE_STATE/zips-asked"
run acme/app 265 --days 2 --dry-run
expect "--days 2 reads the reports of the last two days only" "$(sort -n "$FAKE_STATE/zips-asked" | tr '\n' ' ')" "104 401 501 "

run acme/app 265
expect "without --dry-run it exits 0" "$status" 0
case "$(cat "$FAKE_STATE/posted.md")" in *'`rust: alpha::first` | 3'*) ;; *) fail "the posted comment is not the list" ;; esac

# GitHub answers a server error now and then: the read is made again, and what a failed read printed is not used.
rm -f "$FAKE_STATE/zips-asked" "$FAKE_STATE/posted.md"
echo 2 > "$FAKE_STATE/server-errors-zip-103"
echo 2 > "$FAKE_STATE/server-errors-list-flaky-web-2"
run acme/app 265 --dry-run
expect "reads that ended in a server error twice are made a third time" "$status" 0
expect "the report is downloaded three times" "$(grep -c '^103$' "$FAKE_STATE/zips-asked")" 3
case "$output" in *'| `rust: beta::second` | 1 | fix/b |'*) ;; *) fail "the report read at last is not listed: $output" ;; esac
case "$output" in *'| `web: src/a.test.tsx > suite > it` | 1 | fix/b |'*) ;; *) fail "the list read at last is not used: $output" ;; esac
case "$output" in *"partial answer"*|*"Server Error"*) fail "a failed read's answer or words were used: $output" ;; esac

# A report that GitHub does not give after three tries is left out and its run named; the rest is posted.
rm -f "$FAKE_STATE/zips-asked"
echo 3 > "$FAKE_STATE/server-errors-zip-103"
run acme/app 265
expect "a report that cannot be read is left out, and the list is posted" "$status" 0
expect "no read is made a fourth time" "$(grep -c '^103$' "$FAKE_STATE/zips-asked")" 3
case "$output" in *"reading repos/acme/app/actions/artifacts/103/zip: gh: Server Error (HTTP 502)"*) ;; *) fail "the read and gh's words are not said: $output" ;; esac
posted="$(cat "$FAKE_STATE/posted.md")"
case "$posted" in *"**Reports not read:**"*"- https://github.com/acme/app/actions/runs/12"*) ;; *) fail "the run whose report was left out is not named: $posted" ;; esac
case "$posted" in *"beta::second"*) fail "a report that was left out was listed: $posted" ;; esac
case "$posted" in *'| `rust: alpha::first` | 2 | feat/a, main |'*) ;; *) fail "the other reports are not listed: $posted" ;; esac
rm -f "$FAKE_STATE/server-errors-zip-103"
run acme/app 265 --dry-run
case "$output" in *"Reports not read"*) fail "a week read whole names reports not read: $output" ;; esac

# The list of a name is not left out: a week without that part's flakes would not say so.
echo 3 > "$FAKE_STATE/server-errors-list-flaky-e2e-4"
rm -f "$FAKE_STATE/posted.md"
run acme/app 265
expect "a list that cannot be read ends the script" "$status" 75
[ ! -e "$FAKE_STATE/posted.md" ] || fail "a week that was not read whole was posted"
rm -f "$FAKE_STATE/server-errors-list-flaky-e2e-4"

# Any other failure ends it at once, with gh's status, and is not read again.
rm -f "$FAKE_STATE/zips-asked"
touch "$FAKE_STATE/no-access-zip-401"
run acme/app 265 --dry-run
expect "a failure that is not a server error ends the script, with gh's status" "$status" 1
expect "and is not read again" "$(grep -c '^401$' "$FAKE_STATE/zips-asked")" 1
case "$output" in *"HTTP 404"*) ;; *) fail "gh's words are not said: $output" ;; esac
rm -f "$FAKE_STATE/no-access-zip-401"

rm -f "$FAKE_STATE"/artifacts-*.json "$FAKE_STATE/posted.md"
run acme/app 265
case "$(cat "$FAKE_STATE/posted.md")" in *"None this week"*) ;; *) fail "a quiet week is not said to be quiet: $(cat "$FAKE_STATE/posted.md")" ;; esac

run acme/app
expect "a missing issue number is a usage error" "$status" 2
run acme/app 265 --days x
expect "a days that is not a number is a usage error" "$status" 2
run app 265
expect "a repository that is not owner/name is a usage error" "$status" 2

[ "$failures" -eq 0 ] && echo "flaky-weekly: ok"
exit "$failures"
