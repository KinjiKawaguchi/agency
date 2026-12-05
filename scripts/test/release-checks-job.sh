#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-please.yml (taken from the workflow file as it is) with a stand-in for gh: the held pr.yml run
# (the pull_request event, action_required) of each release branch's newest commit is approved, a run that is not held is left alone, a run of
# another repository or of another commit is never approved, a branch that is not a release branch is not touched, and one failure does not keep
# the others from being tried (the job fails at the end).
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
# api repos/o/r/git/ref/heads/<branch> --jq .object.sha: the newest commit, "sha-<branch>" (none for a branch in FAKE_NO_REF).
# api repos/o/r/actions/workflows/<file>/runs?...: the file runs/<branch>.json of the test for pr.yml, as the API answers, after FAKE_LATE calls;
# no run for another file (ci.yml runs on no pull request).
# api -X POST repos/o/r/actions/runs/<id>/approve: noted; fails for an id in FAKE_FAIL.
[ "$1" = api ] || { echo "gh stand-in: unexpected $*" >&2; exit 64; }
case "$*" in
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
    data="$FAKE_DIR/runs/$branch.json"
    if [ "$file" = pr.yml ] && [ -f "$data" ] && [ "$(wc -l < "$count")" -gt "${FAKE_LATE:-0}" ]; then cat "$data"; else echo '{"workflow_runs":[]}'; fi ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
run() { # <PULL_REQUESTS json> [NAME=value ...]
  : > "$work/log"
  rm -f "$work"/count-*
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" FAKE_DIR="$work" POLL_SECONDS=0 GH_TOKEN=x GH_REPO=o/r PULL_REQUESTS="$1" "${@:2}" bash -eo pipefail "$work/job.sh" 2>&1)" || status=$?
}
approved() { grep -c -- "-X POST" "$work/log" || true; }
node="release-please--branches--main--components--agency"
desktop="release-please--branches--main--components--desktop"
both="[{\"headBranchName\":\"$node\"},{\"headBranchName\":\"$desktop\"}]"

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
runs_of "$node" "$(held 11)"
runs_of "$desktop" "$(held 22)"
run "$both"
[ "$status" -eq 0 ] || fail "two held runs: wanted success, got $status: $output"
{ grep -q "actions/runs/11/approve" "$work/log" && grep -q "actions/runs/22/approve" "$work/log"; } || fail "each held run is approved: $(cat "$work/log")"
grep -q "head_sha=sha-$node" "$work/log" || fail "the run is looked for by the branch's newest commit: $(cat "$work/log")"
grep -q "event=pull_request" "$work/log" || fail "only a run of the pull_request event is looked for: $(cat "$work/log")"
runs_of release-please--branches--main "$(held 11)"
run "[{\"headBranchName\":\"release-please--branches--main\"}]"
[ "$status" -eq 0 ] || fail "the branch of a single-package release is a release branch: $status $output"

runs_of "$node" "$(entry 11 in_progress null 2026-12-02T12:00:00Z)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that is not held is left alone: $status $(cat "$work/log")"

runs_of "$node" "$(held 11)" "$(entry 12 completed success 2026-12-02T12:05:00Z)"
run "[{\"headBranchName\":\"$node\"}]"
[ "$(approved)" -eq 0 ] || fail "an older held run is approved although the newest run is not held: $(cat "$work/log")"
runs_of "$node" "$(entry 12 completed success 2026-12-02T12:00:00Z)" "$(entry 11 completed action_required 2026-12-02T12:05:00Z)"
run "[{\"headBranchName\":\"$node\"}]"
grep -q "actions/runs/11/approve" "$work/log" || fail "the newest run, held, is not approved: $(cat "$work/log")"

runs_of "$node" "$(held 33 fork/r)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run from another repository is approved: $status $(cat "$work/log")"

runs_of "$node" "$(held 11)"
# The API ignores a query parameter it does not know, so the answer is checked as well: a run of another event or of another commit is not approved.
runs_of "$node" "$(held 41 o/r push)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another event is approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 42 o/r pull_request sha-older)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another commit is approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 43 o/r push)" "$(held 44 o/r pull_request sha-older)" "$(held 45)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -eq 0 ] && grep -q "actions/runs/45/approve" "$work/log" && [ "$(approved)" -eq 1 ]; } || fail "of three runs the one of the commit and the event is the one approved: $status $(cat "$work/log")"
runs_of "$node" "$(held 11)"
run "[{\"headBranchName\":\"$node\"}]" FAKE_LATE=5
{ [ "$status" -eq 0 ] && grep -q "actions/runs/11/approve" "$work/log"; } || fail "the run is made a few seconds after the push: the job waits for it: $status $output"
run "[{\"headBranchName\":\"$node\"}]" FAKE_LATE=100
[ "$status" -ne 0 ] || fail "no run for the commit must fail the job, not pass quietly"
run "[{\"headBranchName\":\"$node\"},{\"headBranchName\":\"$desktop\"}]" FAKE_FAIL=11
{ [ "$status" -ne 0 ] && grep -q "actions/runs/22/approve" "$work/log"; } || fail "an approval that fails must fail the job, and the next branch is still tried: $status $(cat "$work/log")"
run "[{\"headBranchName\":\"$node\"},{\"headBranchName\":\"$desktop\"}]" FAKE_NO_REF="$node"
{ [ "$status" -ne 0 ] && grep -q "actions/runs/22/approve" "$work/log" && ! grep -q "actions/runs/11/approve" "$work/log"; } || fail "a branch that cannot be read fails the job and keeps the next one from nothing: $status $(cat "$work/log")"

run "[{\"headBranchName\":\"main\"},{\"headBranchName\":\"$desktop\"}]"
{ [ "$status" -ne 0 ] && grep -q "actions/runs/22/approve" "$work/log"; } || fail "a branch that is not a release branch fails the job and keeps the release branch after it from being tried: $status $(cat "$work/log")"
case "$(cat "$work/log")" in *"branch=main&"*) fail "a run was looked for on a branch that is not a release branch" ;; esac
for bad in "release-please--branches--main--components--Agency" "release-please--branches--main--components--a;b" "x-release-please--branches--main" "release-please--branches--main--components--"; do
  run "[{\"headBranchName\":\"$bad\"}]"
  { [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a release branch: $status $(cat "$work/log")"
done
run "[]"
[ "$status" -ne 0 ] || fail "no release pull request must fail the job, not pass quietly"
# Only the run of pr.yml is looked for: ci.yml runs on no pull request (pr-result is the one required check), so a wait for its run would fail every release.
runs_of "$node" "$(held 11)"
run "[{\"headBranchName\":\"$node\"}]"
{ [ "$status" -eq 0 ] && grep -q "actions/workflows/pr.yml/runs?branch=$node&event=pull_request&head_sha=sha-$node" "$work/log"; } || fail "the run of pr.yml is looked for by the branch, the event and the commit: $status $(cat "$work/log")"
! grep -q "workflows/ci.yml" "$work/log" || fail "a run of ci.yml is waited for: $(cat "$work/log")"

[ "$failures" -eq 0 ] && echo "release checks job: ok"
exit "$failures"
