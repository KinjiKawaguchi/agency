#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-please.yml (taken from the workflow file as it is) with a stand-in for gh: the held pr.yml run
# (the pull_request event, action_required) of each release branch's newest commit is approved, a run that is not held is left alone, a run of
# another repository or of another commit is never approved, a branch that is not a release branch is not touched, and one failure does not keep
# the others from being tried (the job fails at the end). The release branches are the open pull requests of this repository that the stand-in lists.
# The branch of the component `agency` is approved only when web/src/perf/judging.ts says `judge` both in its newest commit and on main.
set -euo pipefail
cd "$(dirname "$0")/../.."
workflow=.github/workflows/release-please.yml
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/runs"

# The job's run script: the lines after `run: |` of its step, up to the next line at a lower indent.
awk '
  /^  checks:/ { job = 1; next }
  job && /^  [A-Za-z_-]+:/ { exit }
  job && /^        run: \|/ { grab = 1; next }
  grab && /^          / { sub(/^          /, ""); print; next }
  grab { exit }
' "$workflow" > "$work/job.sh"
[ -s "$work/job.sh" ] || { echo "could not find the run script of the 'checks' job" >&2; exit 1; }

cat > "$work/bin/gh" <<'GH'
#!/bin/bash
# api --paginate repos/o/r/pulls?state=open...: the pull requests of the file pulls.json of the test, as the API answers.
# api repos/o/r/git/ref/heads/<branch> --jq .object.sha: the newest commit, "sha-<branch>" (none for a branch in FAKE_NO_REF).
# api repos/o/r/actions/workflows/<file>/runs?...: the file runs/<branch>.json of the test for pr.yml, as the API answers, after FAKE_LATE calls;
# no run for another file (main.yml runs on no pull request).
# api -H <accept> repos/o/r/contents/web/src/perf/judging.ts?ref=<sha or main>: the file judging.ts of the test (judging-main.ts for main), as it is;
# a failure when there is none.
# api -X POST repos/o/r/actions/runs/<id>/approve: noted; fails for an id in FAKE_FAIL.
[ "$1" = api ] || { echo "gh stand-in: unexpected $*" >&2; exit 64; }
case "$*" in
  *"/pulls?state=open"*) cat "$FAKE_DIR/pulls.json" ;;
  *"-X POST "*"/approve") echo "$*" >> "$FAKE_LOG"
    id="${*%/approve}"; id="${id##*/}"
    case " ${FAKE_FAIL:-} " in *" $id "*) echo "gh: HTTP 403" >&2; exit 1 ;; esac ;;
  *"/contents/web/src/perf/judging.ts?ref="*) echo "$*" >> "$FAKE_LOG"
    file="$FAKE_DIR/judging.ts"
    case "$*" in *"?ref=main") file="$FAKE_DIR/judging-main.ts" ;; esac
    if [ -f "$file" ]; then cat "$file"; else echo "gh: HTTP 404" >&2; exit 1; fi ;;
  *"/git/ref/heads/"*) branch="${2##*/}"
    case " ${FAKE_NO_REF:-} " in *" $branch "*) echo "gh: HTTP 404" >&2; exit 1 ;; esac
    echo "sha-$branch" ;;
  *"/actions/workflows/"*"/runs?"*) echo "$*" >> "$FAKE_LOG"
    file="${2#*/workflows/}"; file="${file%%/*}"
    branch="${2#*branch=}"; branch="${branch%%&*}"
    count="$FAKE_DIR/count-$file-$branch"; echo x >> "$count"
    data="$FAKE_DIR/runs/$branch.json"
    if [ "$file" = pr.yml ] && [ -f "$data" ] && [ "$(wc -l < "$count")" -gt "${FAKE_LATE:-0}" ]; then cat "$data"; else echo '{"workflow_runs":[]}'; fi ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
# open_pulls <branch>...: the open pull requests of this repository that the API lists, one for each branch; `fork:<branch>` is one from a fork.
open_pulls() {
  local list="" one repo branch
  for one in "$@"; do
    repo=o/r branch="$one"
    case "$one" in fork:*) repo=fork/r branch="${one#fork:}" ;; esac
    list="$list${list:+,}{\"head\":{\"ref\":\"$branch\",\"repo\":{\"full_name\":\"$repo\"}}}"
  done
  printf '[%s]' "$list" > "$work/pulls.json"
}
run() { # <branch>... [NAME=value ...]: the open pull requests are those of the branches; a word with = is a variable of the environment
  local branches=() settings=()
  for one in "$@"; do case "$one" in *=*) settings+=("$one") ;; *) branches+=("$one") ;; esac; done
  open_pulls "${branches[@]}"
  : > "$work/log"
  rm -f "$work"/count-*
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" FAKE_DIR="$work" POLL_SECONDS=0 GH_TOKEN=x GH_REPO=o/r "${settings[@]}" bash -eo pipefail "$work/job.sh" 2>&1)" || status=$?
}
approved() { grep -c -- "-X POST" "$work/log" || true; }
node="release-please--branches--main--components--agency"
desktop="release-please--branches--main--components--desktop"

# entry <id> <status> <conclusion|null> <created_at> [repository [event [commit]]]: one run as the API gives it; the commit is the branch's newest by default.
entry() {
  local conclusion="\"$3\""
  [ "$3" = null ] && conclusion=null
  printf '{"id":%s,"status":"%s","conclusion":%s,"created_at":"%s","event":"%s","head_sha":"%s","head_repository":{"full_name":"%s"}}' \
    "$1" "$2" "$conclusion" "$4" "${6:-pull_request}" "${7:-@SHA@}" "${5:-o/r}"
}
# runs_of <branch> <entry>...: what the API answers for the branch.
runs_of() {
  local branch="$1" list="" one
  shift
  for one in "$@"; do list="$list${list:+,}$one"; done
  printf '{"workflow_runs":[%s]}' "${list//@SHA@/sha-$branch}" > "$work/runs/$branch.json"
}
held() { entry "$1" completed action_required 2026-12-02T12:00:00Z "${@:2}"; }
# judging <line>...: what web/src/perf/judging.ts holds, on the branch and on main.
judging() { printf '%s\n' "$@" | tee "$work/judging.ts" > "$work/judging-main.ts"; }
judge="export const JUDGING: Judging = 'judge'"
judging "$judge"
runs_of "$node" "$(held 11)"
runs_of "$desktop" "$(held 22)"
run "$node" "$desktop"
[ "$status" -eq 0 ] || fail "two held runs: wanted success, got $status: $output"
{ grep -q "actions/runs/11/approve" "$work/log" && grep -q "actions/runs/22/approve" "$work/log"; } || fail "each held run is approved: $(cat "$work/log")"
grep -q "head_sha=sha-$node" "$work/log" || fail "the run is looked for by the branch's newest commit: $(cat "$work/log")"
grep -q "event=pull_request" "$work/log" || fail "only a run of the pull_request event is looked for: $(cat "$work/log")"
runs_of release-please--branches--main "$(held 11)"
run release-please--branches--main
[ "$status" -eq 0 ] || fail "the branch of a single-package release is a release branch: $status $output"

runs_of "$node" "$(entry 11 in_progress null 2026-12-02T12:00:00Z)"
run "$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that is not held is left alone: $status $(cat "$work/log")"

runs_of "$node" "$(held 11)" "$(entry 12 completed success 2026-12-02T12:05:00Z)"
run "$node"
[ "$(approved)" -eq 0 ] || fail "an older held run is approved although the newest run is not held: $(cat "$work/log")"
runs_of "$node" "$(entry 12 completed success 2026-12-02T12:00:00Z)" "$(entry 11 completed action_required 2026-12-02T12:05:00Z)"
run "$node"
grep -q "actions/runs/11/approve" "$work/log" || fail "the newest run, held, is not approved: $(cat "$work/log")"

runs_of "$node" "$(held 33 fork/r)"
run "$node"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run from another repository is approved: $status $(cat "$work/log")"

runs_of "$node" "$(held 11)"
# The API ignores a query parameter it does not know, so the answer is checked as well: a run of another event or of another commit is not approved.
runs_of "$node" "$(held 41 o/r push)"
run "$node"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another event is approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 42 o/r pull_request sha-older)"
run "$node"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another commit is approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 43 o/r push)" "$(held 44 o/r pull_request sha-older)" "$(held 45)"
run "$node"
{ [ "$status" -eq 0 ] && grep -q "actions/runs/45/approve" "$work/log" && [ "$(approved)" -eq 1 ]; } || fail "of three runs the one of the commit and the event is the one approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 11)"
run "$node" FAKE_LATE=5
{ [ "$status" -eq 0 ] && grep -q "actions/runs/11/approve" "$work/log"; } || fail "the run is made a few seconds after the push: the job waits for it: $status $output"
run "$node" FAKE_LATE=100
[ "$status" -ne 0 ] || fail "no run for the commit must fail the job, not pass quietly"
run "$node" "$desktop" FAKE_FAIL=11
{ [ "$status" -ne 0 ] && grep -q "actions/runs/22/approve" "$work/log"; } || fail "an approval that fails must fail the job, and the next branch is still tried: $status $(cat "$work/log")"
run "$node" "$desktop" FAKE_NO_REF="$node"
{ [ "$status" -ne 0 ] && grep -q "actions/runs/22/approve" "$work/log" && ! grep -q "actions/runs/11/approve" "$work/log"; } || fail "a branch that cannot be read fails the job and keeps the next one from nothing: $status $(cat "$work/log")"

# An open pull request that is not a release pull request is not looked at, and does not fail the job.
run feat/x "$desktop"
{ [ "$status" -eq 0 ] && grep -q "actions/runs/22/approve" "$work/log" && [ "$(approved)" -eq 1 ]; } || fail "a pull request that is not a release pull request is left out, and the release branch is approved: $status $(cat "$work/log")"
case "$(cat "$work/log")" in *"branch=feat"*) fail "a run was looked for on a branch that is not a release branch" ;; esac
# A fork's pull request with the name of a release branch is not listed as one.
run "fork:$node" "$desktop"
{ [ "$status" -eq 0 ] && grep -q "actions/runs/22/approve" "$work/log" && ! grep -q "branch=$node" "$work/log" && [ "$(approved)" -eq 1 ]; } || fail "a fork's pull request named like a release branch is approved: $status $(cat "$work/log")"
run "fork:$node"
{ [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "only a fork's pull request is open: nothing is looked for, and the job fails: $status $(cat "$work/log")"
for bad in "release-please--branches--main--components--Agency" "release-please--branches--main--components--a;b" "x-release-please--branches--main" "release-please--branches--main--components--"; do
  run "$bad"
  { [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a release branch: $status $(cat "$work/log")"
done
run
[ "$status" -ne 0 ] || fail "no release pull request must fail the job, not pass quietly"
# Only the run of pr.yml is looked for: main.yml runs on no pull request (pr-result is the one required check), so a wait for its run would fail every release.
runs_of "$node" "$(held 11)"
run "$node"
{ [ "$status" -eq 0 ] && grep -q "actions/workflows/pr.yml/runs?branch=$node&event=pull_request&head_sha=sha-$node" "$work/log"; } || fail "the run of pr.yml is looked for by the branch, the event and the commit: $status $(cat "$work/log")"
! grep -q "workflows/main.yml" "$work/log" || fail "a run of main.yml is waited for: $(cat "$work/log")"

# The release of the component `agency` is approved only when the web's limits are judged at the commit that is approved. The other components are not
# held to it: the desktop's held run is approved in each of these rows.
runs_of "$desktop" "$(held 22)"
run "$node"
grep -q "contents/web/src/perf/judging.ts?ref=sha-$node" "$work/log" || fail "judging.ts is read at the branch's newest commit: $(cat "$work/log")"
grep -q "contents/web/src/perf/judging.ts?ref=main" "$work/log" || fail "judging.ts is read on main: $(cat "$work/log")"
grep -q "actions/runs/11/approve" "$work/log" || fail "judge: the run is not approved: $status $output"
run "$desktop"
! grep -q "judging.ts" "$work/log" || fail "judging.ts is read for another component: $(cat "$work/log")"
not_judged() { # <what>: with judging.ts as it is now, the agency run is not approved, the job says why, and the desktop's is approved
  run "$node" "$desktop"
  { [ "$status" -ne 0 ] && ! grep -q "actions/runs/11/approve" "$work/log" && grep -q "actions/runs/22/approve" "$work/log"; } || fail "$1: the agency run is approved, or the desktop's is not: $status $(cat "$work/log")"
  case "$output" in *web/src/perf/judging.ts*"#5782"*) ;; *) fail "$1: the output does not name the file and #5782: $output" ;; esac
}
judging "export const JUDGING: Judging = 'record'"
not_judged record
judging "// $judge" "export const JUDGING: Judging = 'record'"
not_judged "judge only in a comment"
judging "export type Judging = 'judge' | 'record'"
not_judged "no constant"
record="export const JUDGING: Judging = 'record'"
judging "$judge"
echo "$record" > "$work/judging-main.ts"
not_judged "record on main only"
judging "$judge"
echo "$record" > "$work/judging.ts"
not_judged "record on the branch only"
judging "$judge"
rm "$work/judging-main.ts"
not_judged "a file that cannot be read on main"
judging "$judge"
rm "$work/judging.ts"
not_judged "a file that cannot be read on the branch"

[ "$failures" -eq 0 ] && echo "release checks job: ok"
exit "$failures"
