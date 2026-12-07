#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-snapshot.yml (taken from the workflow file as it is) with a stand-in for gh: the held pr.yml run (the
# pull_request event, action_required) of the snapshot branch's newest commit is approved; a run that is not held is left alone; a run of another
# repository, of another event or of another commit is never approved; no run for the commit fails the job (the pull request has no checks), as does
# an approval that fails; a branch that is not a snapshot's is refused; and the job never dispatches pr.yml (a dispatched run's pr-result is not the
# pull request's, which is what the ruleset counts).
#
#   scripts/test/snapshot-checks-job.sh
#
# WORKFLOW names the workflow file to take the script from, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
workflow="${WORKFLOW:-.github/workflows/release-snapshot.yml}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"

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
# api repos/o/r/git/ref/heads/<branch> --jq .object.sha: the newest commit, "sha-<branch>" (none when FAKE_NO_REF is set).
# api repos/o/r/actions/workflows/pr.yml/runs?...: the file runs.json of the test, as the API answers, after FAKE_LATE calls.
# api -X POST repos/o/r/actions/runs/<id>/approve: noted; fails for an id in FAKE_FAIL.
# workflow run: noted as a dispatch, which this job must never make.
case "$1" in
  workflow) echo "dispatch $*" >> "$FAKE_LOG"; exit 0 ;;
  api) ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
case "$*" in
  *"-X POST "*"/approve") echo "$*" >> "$FAKE_LOG"
    id="${*%/approve}"; id="${id##*/}"
    case " ${FAKE_FAIL:-} " in *" $id "*) echo "gh: HTTP 403" >&2; exit 1 ;; esac ;;
  *"/git/ref/heads/"*)
    [ -z "${FAKE_NO_REF:-}" ] || { echo "gh: HTTP 404" >&2; exit 1; }
    echo "sha-${2##*/heads/}" ;;
  *"/actions/workflows/pr.yml/runs?"*) echo "$*" >> "$FAKE_LOG"
    count="$FAKE_DIR/count"; echo x >> "$count"
    if [ "$(wc -l < "$count")" -gt "${FAKE_LATE:-0}" ]; then cat "$FAKE_DIR/runs.json"; else echo '{"workflow_runs":[]}'; fi ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
branch="test/keep-data-v0.8.0"
# entry <id> <status> <conclusion|null> <created_at> [repository [event [commit]]]: one run as the API gives it; the commit is the branch's newest by default.
entry() {
  local conclusion="\"$3\""
  [ "$3" = null ] && conclusion=null
  printf '{"id":%s,"status":"%s","conclusion":%s,"created_at":"%s","event":"%s","head_sha":"%s","head_repository":{"full_name":"%s"}}' \
    "$1" "$2" "$conclusion" "$4" "${6:-pull_request}" "${7:-sha-$branch}" "${5:-o/r}"
}
runs() { local list="" one; for one in "$@"; do list="$list${list:+,}$one"; done; printf '{"workflow_runs":[%s]}' "$list" > "$work/runs.json"; }
held() { entry "$1" completed action_required 2026-12-02T12:00:00Z "${@:2}"; }
run() { # <BRANCH> [NAME=value ...]
  : > "$work/log"
  rm -f "$work/count"
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" FAKE_DIR="$work" POLL_SECONDS=0 GH_TOKEN=x GH_REPO=o/r BRANCH="$1" "${@:2}" bash -eo pipefail "$work/job.sh" 2>&1)" || status=$?
}
approved() { grep -c -- "-X POST" "$work/log" || true; }

runs "$(held 11)"
run "$branch"
[ "$status" -eq 0 ] || fail "a held run: wanted success, got $status: $output"
grep -q "actions/runs/11/approve" "$work/log" || fail "the held run is approved: $(cat "$work/log")"
grep -q "actions/workflows/pr.yml/runs?branch=$branch&event=pull_request&head_sha=sha-$branch" "$work/log" || fail "the run of pr.yml is looked for by the branch, the event and the commit: $(cat "$work/log")"
grep -q dispatch "$work/log" && fail "the job dispatches a workflow, and the check of a dispatched run is not the pull request's: $(cat "$work/log")"

runs "$(entry 11 in_progress null 2026-12-02T12:00:00Z)"
run "$branch"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that is not held is left alone: $status $(cat "$work/log")"
runs "$(entry 11 completed success 2026-12-02T12:00:00Z)"
run "$branch"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that passed is left alone: $status $(cat "$work/log")"

runs "$(held 11)" "$(entry 12 completed success 2026-12-02T12:05:00Z)"
run "$branch"
[ "$(approved)" -eq 0 ] || fail "an older held run is approved although the newest run is not held: $(cat "$work/log")"
runs "$(entry 12 completed success 2026-12-02T12:00:00Z)" "$(entry 11 completed action_required 2026-12-02T12:05:00Z)"
run "$branch"
grep -q "actions/runs/11/approve" "$work/log" || fail "the newest run, held, is not approved: $(cat "$work/log")"

# The API ignores a query parameter it does not know, so the answer is checked as well.
runs "$(held 33 fork/r)"
run "$branch"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run from another repository is approved: $status $(cat "$work/log")"
runs "$(held 41 o/r push)"
run "$branch"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another event is approved: $status $(cat "$work/log")"
runs "$(held 42 o/r pull_request sha-older)"
run "$branch"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another commit is approved: $status $(cat "$work/log")"
runs "$(held 43 o/r push)" "$(held 44 o/r pull_request sha-older)" "$(held 45)"
run "$branch"
{ [ "$status" -eq 0 ] && grep -q "actions/runs/45/approve" "$work/log" && [ "$(approved)" -eq 1 ]; } || fail "of three runs the one of the commit and the event is the one approved: $status $(cat "$work/log")"

runs "$(held 11)"
run "$branch" FAKE_LATE=5
{ [ "$status" -eq 0 ] && grep -q "actions/runs/11/approve" "$work/log"; } || fail "the run is made a few seconds after the push: the job waits for it: $status $output"
run "$branch" FAKE_LATE=100
[ "$status" -ne 0 ] || fail "no run for the commit must fail the job, not pass quietly"
case "$output" in *"::error::"*"reopen"*) ;; *) fail "no run does not say to close and reopen the pull request: $output" ;; esac
run "$branch" FAKE_FAIL=11
[ "$status" -ne 0 ] || fail "an approval that fails must fail the job, since the pull request would have no checks"
case "$output" in *"::error::"*"reopen"*) ;; *) fail "a failed approval does not say to close and reopen the pull request: $output" ;; esac
run "$branch" FAKE_NO_REF=1
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a branch that cannot be read fails the job: $status $(cat "$work/log")"
case "$output" in *"could not read the newest commit"*) ;; *) fail "a branch that cannot be read is not said so: $output" ;; esac
[ ! -s "$work/log" ] || fail "a run is looked for although the newest commit is not known: $(cat "$work/log")"

for bad in "main" "test/keep-data-v0.8" "test/keep-data-v0.8.0; rm -rf x" "feat/test/keep-data-v0.8.0" "test/keep-data-vX.Y.Z" "test/keep-data-v0.8.0-x"; do
  run "$bad"
  { [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a snapshot branch: $status '$(cat "$work/log")'"
done

[ "$failures" -eq 0 ] && echo "snapshot checks job: ok"
exit "$failures"
