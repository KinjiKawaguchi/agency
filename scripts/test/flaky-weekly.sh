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

FAKE_STATE="$work"; export FAKE_STATE
run() { set +e; output="$(PATH="$fakes:$PATH" "$script" "$@" 2>&1)"; status=$?; set -e; }
annotation() { printf '{"title":"Flaky test","message":"%s","annotation_level":"warning"}' "$1"; }

# GitHub lists at most 1,000 runs for one period, so the script asks for each six hours of each of the eight dates (7 days
# ago to today). The runs are on the first date, on a window in the middle of the week that GitHub says holds more than it
# lists, and on today's first window: a script that asked for the last days only, or took the first window of each, would
# miss one of them.
oldest="$(date -u -d "7 days ago" +%F)" middle="$(date -u -d "3 days ago" +%F)" today="$(date -u +%F)"
echo '{"total_count":2,"workflow_runs":[
 {"id":11,"head_branch":"feat/a","html_url":"https://example.test/runs/11"},
 {"id":12,"head_branch":"fix/b","html_url":"https://example.test/runs/12"}]}' > "$work/runs-${oldest}T00.json"
echo '{"total_count":1288,"workflow_runs":[
 {"id":14,"head_branch":"feat/c","html_url":"https://example.test/runs/14"}]}' > "$work/runs-${middle}T12.json"
echo '{"total_count":1,"workflow_runs":[
 {"id":13,"head_branch":"main","html_url":"https://example.test/runs/13"}]}' > "$work/main-runs-${today}T00.json"
# The runs before the checks became reusable workflows name their jobs rust, web and e2e; the later ones `rust / test`, `web / test` and
# `e2e / browser`, in parts since the suite is cut into four (`e2e / browser (2)`), (and `e2e / nodes`, which writes no flaky report).
for id in 11 13 14; do
  cat > "$work/jobs-$id.json" <<JSON
{"jobs":[{"id":${id}1,"name":"rust"},{"id":${id}2,"name":"web"},{"id":${id}3,"name":"e2e"},{"id":${id}4,"name":"words"}]}
JSON
done
cat > "$work/jobs-12.json" <<JSON
{"jobs":[{"id":121,"name":"rust / test"},{"id":122,"name":"web / test"},{"id":123,"name":"e2e / browser (2)"},{"id":124,"name":"words"},{"id":125,"name":"e2e / nodes"}]}
JSON
echo "[$(annotation 'e2e: never-read-nodes')]" > "$work/annotations-125.json"
echo "[$(annotation 'rust: alpha::first'),{\"title\":\"something else\",\"message\":\"x\"}]" > "$work/annotations-111.json"
echo "[$(annotation 'rust: only-in-the-big-window')]" > "$work/annotations-141.json"
echo "[$(annotation 'web: src/a.test.tsx > suite > it')]" > "$work/annotations-112.json"
# The same test twice in one run (two attempts): it is counted twice, and its branch is listed once.
echo "[$(annotation 'rust: alpha::first'),$(annotation 'rust: alpha::first')]" > "$work/annotations-121.json"
echo "[$(annotation 'e2e: chromium > desk.spec.ts > opens')]" > "$work/annotations-123.json"
# A pull request's run is of pr.yml, whose jobs are named for its own (area-rust / test).
echo '{"total_count":1,"workflow_runs":[
 {"id":15,"head_branch":"feat/d","html_url":"https://example.test/runs/15"}]}' > "$work/pr-runs-${middle}T00.json"
echo '{"jobs":[{"id":151,"name":"area-rust / test"},{"id":152,"name":"area-web / test"},{"id":153,"name":"area-e2e / browser"},{"id":154,"name":"area-repo / words"}]}' > "$work/jobs-15.json"
echo "[$(annotation 'rust: in-a-pull-request')]" > "$work/annotations-151.json"
echo "[$(annotation 'web: src/b.test.tsx > in a pull request')]" > "$work/annotations-152.json"
echo "[$(annotation 'e2e: chromium > talk.spec.ts > in a pull request')]" > "$work/annotations-153.json"
echo "[$(annotation 'rust: never-read-words')]" > "$work/annotations-154.json"
# A job that is not one of the three is not read, even when it has such an annotation.
echo "[$(annotation 'rust: never-read')]" > "$work/annotations-114.json"

run acme/app 265 --dry-run
expect "a dry run exits 0" "$status" 0
case "$output" in *"## Tests that passed only on a retry: "*) ;; *) fail "no heading: $output" ;; esac
expect "each time a test was flaky is counted" "$(printf '%s\n' "$output" | grep -c '^| `rust: alpha::first` | 3 |')" 1
case "$output" in *'| `rust: alpha::first` | 3 | feat/a, fix/b | the node team |'*) ;; *) fail "the rust test is not listed with its branches and owner: $output" ;; esac
case "$output" in *'| `web: src/a.test.tsx > suite > it` | 1 | feat/a | the client team (web) |'*) ;; *) fail "the web test is not listed: $output" ;; esac
case "$output" in *'| `e2e: chromium > desk.spec.ts > opens` | 1 | fix/b | the client team (web) |'*) ;; *) fail "the e2e test is not listed: $output" ;; esac
case "$output" in *"never-read"*) fail "a job that is not rust, web, or e2e was read" ;; esac
for flaky in 'rust: in-a-pull-request' 'web: src/b.test.tsx > in a pull request' 'e2e: chromium > talk.spec.ts > in a pull request'; do
  case "$output" in *"| \`$flaky\` | 1 | feat/d |"*) ;; *) fail "a flaky test of a pull request's run of pr.yml is not listed ($flaky): $output" ;; esac
done
case "$output" in *'`x`'*) fail "an annotation that is not a flaky test was listed" ;; esac
expect "the most frequent test comes first" "$(grep -m1 '^| `' <<<"$output" | cut -d'|' -f2)" ' `rust: alpha::first` '
[ ! -e "$work/posted.md" ] || fail "a dry run posted a comment"
for ago in 7 6 5 4 3 2 1 0; do
  day="$(date -u -d "$ago days ago" +%F)"
  case "$(cat "$work/runs-asked")" in *"created=${day}T00:00:00Z..${day}T05:59:59Z "*"per_page=100"*"--paginate"*) ;; *) fail "the runs of $day were not asked for, all pages: $(cat "$work/runs-asked")" ;; esac
done
expect "each six hours of a past day is asked for, of main.yml, ci.yml and pr.yml (and none after now)" "$(grep -c "created=${middle}T" "$work/runs-asked")" 12
expect "no window that starts after now is asked for" "$(grep -c "created=${today}T" "$work/runs-asked")" "$((3 * (10#$(date -u +%H) / 6 + 1)))"
case "$output" in *"Not every run was read"*"${middle}T12:00:00Z..${middle}T17:59:59Z (1288 runs)"*) ;; *) fail "a period that held more runs than GitHub lists is not said: $output" ;; esac
case "$output" in *"only-in-the-big-window"*) ;; *) fail "the runs of a window were not read" ;; esac

rm -f "$work/runs-asked"
run acme/app 265 --days 2 --dry-run
expect "--days 2 asks for three dates" "$(grep -o 'created=[0-9-]*T00' "$work/runs-asked" | sort -u | wc -l | tr -d ' ')" 3
expect "--days 2 asks for nothing older" "$(grep -c "created=${oldest}T" "$work/runs-asked" || true)" 0

run acme/app 265
expect "without --dry-run it exits 0" "$status" 0
[ -f "$work/posted.md" ] || fail "no comment was posted"
case "$(cat "$work/posted.md")" in *'`rust: alpha::first` | 3'*) ;; *) fail "the posted comment is not the list" ;; esac

rm -f "$work"/annotations-*.json "$work/posted.md"
run acme/app 265
case "$(cat "$work/posted.md")" in *"None this week"*) ;; *) fail "a quiet week is not said to be quiet: $(cat "$work/posted.md")" ;; esac

# GitHub answers a server error now and then: the read is made again, and what a failed read printed is not used.
export GH_RETRY_PAUSE=0
rm -f "$work/jobs-asked" "$work/posted.md"
echo "[$(annotation 'rust: after-a-server-error')]" > "$work/annotations-121.json"
echo 2 > "$work/server-errors-12"
run acme/app 265 --dry-run
expect "a read that ended in a server error twice is made a third time" "$status" 0
expect "the run's jobs are read three times" "$(grep -c '^12$' "$work/jobs-asked")" 3
case "$output" in *'| `rust: after-a-server-error` | 1 | fix/b |'*) ;; *) fail "the run whose read failed first is not in the list: $output" ;; esac
case "$output" in *"Server Error"*) fail "a server error that a later read made good is printed: $output" ;; esac
rm -f "$work/jobs-asked"
echo 3 > "$work/server-errors-12"
echo "[$(annotation 'rust: in-a-run-that-was-read')]" > "$work/annotations-111.json"
run acme/app 265
expect "a run whose jobs end in a server error three times is left out, and the list is posted" "$status" 0
expect "no read is made a fourth time" "$(grep -c '^12$' "$work/jobs-asked")" 3
case "$output" in *"reading repos/acme/app/actions/runs/12/jobs: gh: Server Error (HTTP 502)"*) ;; *) fail "the read and gh's words are not said: $output" ;; esac
posted="$(cat "$work/posted.md")"
case "$posted" in *"**Runs not read:**"*"- https://example.test/runs/12"*) ;; *) fail "the run that was left out is not named: $posted" ;; esac
case "$posted" in *"after-a-server-error"*) fail "a run that was left out was listed: $posted" ;; esac
case "$posted" in *'`rust: in-a-run-that-was-read` | 1 | feat/a |'*) ;; *) fail "the other runs are not listed: $posted" ;; esac
rm -f "$work/jobs-asked" "$work/server-errors-12" "$work/posted.md"
# A run with one job whose annotations could not be read keeps what its other jobs gave, and is named once however many of its reads failed.
echo 3 > "$work/server-errors-job-121"
echo 3 > "$work/server-errors-job-122"
echo "[$(annotation 'web: kept-from-a-run-read-in-part')]" > "$work/annotations-123.json"
run acme/app 265 --dry-run
expect "a run whose annotations could not be read is left out, and the list is made" "$status" 0
case "$output" in *'kept-from-a-run-read-in-part'*) ;; *) fail "what the run's other jobs gave is not kept: $output" ;; esac
expect "the run is named once" "$(grep -c '^- https://example.test/runs/12$' <<<"$output")" 1
case "$output" in *"**Runs not read:**"*) ;; *) fail "no runs not read: $output" ;; esac
rm -f "$work"/server-errors-job-*
run acme/app 265 --dry-run
case "$output" in *"Runs not read"*) fail "a week read whole names runs not read: $output" ;; esac
rm -f "$work/jobs-asked"
touch "$work/no-access-12"
run acme/app 265 --dry-run
expect "a failure that is not a server error ends the script, with gh's status" "$status" 1
expect "and is not read again" "$(grep -c '^12$' "$work/jobs-asked")" 1
case "$output" in *"HTTP 404"*) ;; *) fail "gh's words are not said: $output" ;; esac
rm -f "$work/no-access-12"

run acme/app
expect "a missing issue number is a usage error" "$status" 2
run acme/app 265 --days x
expect "a days that is not a number is a usage error" "$status" 2
run app 265
expect "a repository that is not owner/name is a usage error" "$status" 2

[ "$failures" -eq 0 ] && echo "flaky-weekly: ok"
exit "$failures"
