#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-please.yml (taken from the workflow file as it is) with a stand-in for gh: the held ci.yml run
# (the pull_request event, action_required) of each release branch's newest commit is approved, a run that is not held is left alone, a run of
# another repository or of another commit is never approved, a branch that is not a release branch is not touched, and one failure does not keep
# the others from being tried (the job fails at the end). The release branches are the open pull requests of this repository that the stand-in lists.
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
# api repos/o/r/actions/workflows/ci.yml/runs?...: the file runs/<branch>.json of the test, as the API answers, after FAKE_LATE calls.
# api repos/o/r/actions/workflows/pr.yml/runs?...: the file runs/pr-<branch>.json, or a finished run that needs no approval when the test sets none.
# api -X POST repos/o/r/actions/runs/<id>/approve: noted; fails for an id in FAKE_FAIL.
[ "$1" = api ] || { echo "gh stand-in: unexpected $*" >&2; exit 64; }
case "$*" in
  *"/pulls?state=open"*) cat "$FAKE_DIR/pulls.json" ;;
  *"-X POST "*"/approve") echo "$*" >> "$FAKE_LOG"
    id="${*%/approve}"; id="${id##*/}"
    case " ${FAKE_FAIL:-} " in *" $id "*) echo "gh: HTTP 403" >&2; exit 1 ;; esac ;;
  *"/git/ref/heads/"*) branch="${2##*/}"
    case " ${FAKE_NO_REF:-} " in *" $branch "*) echo "gh: HTTP 404" >&2; exit 1 ;; esac
    echo "sha-$branch" ;;
  *"/actions/workflows/"*"/runs?"*) echo "$*" >> "$FAKE_LOG"
    file="${2#*/workflows/}"; file="${file%%/*}"
    branch="${2#*branch=}"; branch="${branch%%&*}"
    count="$FAKE_DIR/count-$file-$branch"; echo x >> "$count"
    data="$FAKE_DIR/runs/$branch.json"; [ "$file" = ci.yml ] || data="$FAKE_DIR/runs/$file-$branch.json"
    if [ "$file" = pr.yml ] && [ ! -f "$data" ]; then
      [ "$(wc -l < "$count")" -gt "${FAKE_LATE:-0}" ] && printf '{"workflow_runs":[{"id":900,"status":"completed","conclusion":"success","created_at":"2026-12-02T12:00:00Z","event":"pull_request","head_sha":"sha-%s","head_repository":{"full_name":"o/r"}}]}' "$branch" || echo '{"workflow_runs":[]}'
    elif [ -f "$data" ] && [ "$(wc -l < "$count")" -gt "${FAKE_LATE:-0}" ]; then cat "$data"; else echo '{"workflow_runs":[]}'; fi ;;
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
# pr_runs_of <branch> <entry>...: what the API answers for the runs of pr.yml of the branch (none set: a finished run, nothing to approve).
pr_runs_of() {
  local branch="$1" list="" one
  shift
  for one in "$@"; do list="$list${list:+,}$one"; done
  printf '{"workflow_runs":[%s]}' "${list//@SHA@/sha-$branch}" > "$work/runs/pr.yml-$branch.json"
}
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
# The run of pr.yml is held just as the run of ci.yml is: each held run of the commit is approved, and one that is not held is left alone.
rm -f "$work"/runs/pr.yml-*
runs_of "$node" "$(entry 11 completed success 2026-12-02T12:00:00Z)"
pr_runs_of "$node" "$(held 55)"
run "$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ] && grep -q "actions/runs/55/approve" "$work/log"; } || fail "the held run of pr.yml is not approved: $status $(cat "$work/log")"
grep -q "actions/workflows/pr.yml/runs?branch=$node&event=pull_request&head_sha=sha-$node" "$work/log" || fail "the run of pr.yml is looked for by the branch, the event and the commit: $(cat "$work/log")"
runs_of "$node" "$(held 11)"
pr_runs_of "$node" "$(held 55)"
run "$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 2 ] && grep -q "actions/runs/11/approve" "$work/log" && grep -q "actions/runs/55/approve" "$work/log"; } || fail "both held runs are approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 11)"
pr_runs_of "$node" "$(entry 55 in_progress null 2026-12-02T12:00:00Z)"
run "$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ] && ! grep -q "actions/runs/55/approve" "$work/log"; } || fail "a run of pr.yml that is not held is approved: $status $(cat "$work/log")"
pr_runs_of "$node" "$(held 56 fork/r)"
run "$node"
{ [ "$status" -ne 0 ] && ! grep -q "actions/runs/56/approve" "$work/log" && grep -q "actions/runs/11/approve" "$work/log"; } || fail "a run of pr.yml from another repository is approved, or stops the run of ci.yml from being approved: $status $(cat "$work/log")"
pr_runs_of "$node" "$(held 57 o/r push)"
run "$node"
{ [ "$status" -ne 0 ] && ! grep -q "actions/runs/57/approve" "$work/log"; } || fail "a run of pr.yml of another event is approved: $status $(cat "$work/log")"
printf '{"workflow_runs":[]}' > "$work/runs/pr.yml-$node.json"
run "$node"
{ [ "$status" -ne 0 ] && grep -q "pr.yml has no pull_request run" <<<"$output" && grep -q "actions/runs/11/approve" "$work/log"; } || fail "no run of pr.yml for the commit must fail the job, after the run of ci.yml was approved: $status $output"
rm -f "$work"/runs/pr.yml-*

[ "$failures" -eq 0 ] && echo "release checks job: ok"
exit "$failures"
