#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-snapshot.yml (taken from the workflow file as it is) with a stand-in for gh that answers `run list`
# by the event it is asked about: a pull request opened with the workflow's own token already has runs of ci.yml on its branch, held for
# approval, and only a run of workflow_dispatch says that the checks were started. So a held pull_request run and no dispatch run make the dispatch;
# a dispatch run already there makes none; a dispatch that fails fails the job; a branch that is not a snapshot's is refused.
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
# run list: the number of runs of the event named by --event (FAKE_HELD for pull_request, FAKE_DISPATCHED for workflow_dispatch of ci.yml,
# FAKE_DISPATCHED_PR of pr.yml), or of all of them with no --event, as `--jq length` would say it. workflow run <file> --ref <ref>: noted; fails when FAKE_NO_DISPATCH is set.
event=""; file=""
for ((i = 1; i <= $#; i++)); do
  if [ "${!i}" = "--event" ]; then j=$((i + 1)); event="${!j}"; fi
  if [ "${!i}" = "--workflow" ]; then j=$((i + 1)); file="${!j}"; fi
done
dispatched=${FAKE_DISPATCHED:-0}; [ "$file" != pr.yml ] || dispatched=${FAKE_DISPATCHED_PR:-0}
case "$1 $2" in
  "run list")
    case "$event" in
      workflow_dispatch) echo "$dispatched" ;;
      pull_request) echo "${FAKE_HELD:-0}" ;;
      "") echo $(( dispatched + ${FAKE_HELD:-0} )) ;;
      *) echo 0 ;;
    esac ;;
  "workflow run")
    shift 2
    case " ${FAKE_NO_DISPATCH:-} " in *" $1 "*|*" all "*) echo "gh: HTTP 500" >&2; exit 1 ;; esac
    echo "$*" >> "$FAKE_LOG" ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
branch="test/keep-data-v0.8.0"
run() { # <BRANCH> [VAR=value ...]
  : > "$work/log"
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" GH_TOKEN=x GH_REPO=o/r BRANCH="$1" "${@:2}" bash -e "$work/job.sh" 2>&1)" || status=$?
}

run "$branch" FAKE_HELD=1
[ "$status" -eq 0 ] || fail "a held pull_request run and no dispatch: wanted success, got $status: $output"
[ "$(cat "$work/log")" = "ci.yml --ref refs/heads/$branch
pr.yml --ref refs/heads/$branch" ] || fail "a held pull_request run is not the checks: ci.yml and pr.yml are run on the branch by their full ref: '$(cat "$work/log")'"

run "$branch"
[ "$status" -eq 0 ] && [ -n "$(cat "$work/log")" ] || fail "no run at all: the dispatch is made: $status '$(cat "$work/log")'"

run "$branch" FAKE_HELD=2 FAKE_DISPATCHED=1 FAKE_DISPATCHED_PR=1
[ "$status" -eq 0 ] || fail "a dispatch run is there already: wanted success, got $status: $output"
[ -z "$(cat "$work/log")" ] || fail "a dispatch run is there already, so none is made again: '$(cat "$work/log")'"
# Each file is looked at by itself: the run of one does not stand for the other.
run "$branch" FAKE_DISPATCHED=1
[ "$status" -eq 0 ] && [ "$(cat "$work/log")" = "pr.yml --ref refs/heads/$branch" ] || fail "a dispatch of ci.yml is there, so only pr.yml is run: $status '$(cat "$work/log")'"
run "$branch" FAKE_DISPATCHED_PR=1
[ "$status" -eq 0 ] && [ "$(cat "$work/log")" = "ci.yml --ref refs/heads/$branch" ] || fail "a dispatch of pr.yml is there, so only ci.yml is run: $status '$(cat "$work/log")'"

run "$branch" FAKE_HELD=1 FAKE_NO_DISPATCH=ci.yml
{ [ "$status" -ne 0 ] && [ "$(cat "$work/log")" = "pr.yml --ref refs/heads/$branch" ]; } || fail "a dispatch of ci.yml that fails must fail the job, and pr.yml is still run: $status '$(cat "$work/log")'"
run "$branch" FAKE_HELD=1 FAKE_NO_DISPATCH=pr.yml
{ [ "$status" -ne 0 ] && [ "$(cat "$work/log")" = "ci.yml --ref refs/heads/$branch" ]; } || fail "a dispatch of pr.yml that fails must fail the job: $status '$(cat "$work/log")'"
run "$branch" FAKE_HELD=1 FAKE_NO_DISPATCH=all
[ "$status" -ne 0 ] || fail "a dispatch that fails must fail the job, since the pull request would have no checks"
case "$output" in *"::error::"*"reopen"*) ;; *) fail "a failed dispatch does not say to close and reopen the pull request: $output" ;; esac

for bad in "main" "test/keep-data-v0.8" "test/keep-data-v0.8.0; rm -rf x" "feat/test/keep-data-v0.8.0" "test/keep-data-vX.Y.Z"; do
  run "$bad" FAKE_HELD=1
  { [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a snapshot branch: $status '$(cat "$work/log")'"
done

[ "$failures" -eq 0 ] && echo "snapshot checks job: ok"
exit "$failures"
