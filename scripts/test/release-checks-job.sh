#!/usr/bin/env bash
# Runs the script of the 'checks' job of release-please.yml (taken from the workflow file as it is) with a stand-in for gh and jq's input:
# every release branch gets a dispatch of ci.yml, a branch that is not a release branch gets none and fails the job, and one dispatch that
# fails does not keep the others from being tried (the job fails at the end).
set -euo pipefail
cd "$(dirname "$0")/../.."
workflow=.github/workflows/release-please.yml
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
# workflow run ci.yml --ref <branch>: noted; fails for a branch named in FAKE_FAIL.
[ "$1 $2" = "workflow run" ] || { echo "gh stand-in: unexpected $*" >&2; exit 64; }
echo "$*" >> "$FAKE_LOG"
case " ${FAKE_FAIL:-} " in *" ${5#refs/heads/} "*) echo "gh: HTTP 500" >&2; exit 1 ;; esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
run() { # <PULL_REQUESTS json> [FAKE_FAIL=branches]
  : > "$work/log"
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" GH_TOKEN=x GH_REPO=o/r PULL_REQUESTS="$1" "${@:2}" bash -e "$work/job.sh" 2>&1)" || status=$?
}
node="release-please--branches--main--components--agency"
desktop="release-please--branches--main--components--desktop"

run "[{\"headBranchName\":\"$node\"},{\"headBranchName\":\"$desktop\"}]"
[ "$status" -eq 0 ] || fail "two release branches: wanted success, got $status: $output"
[ "$(cat "$work/log")" = "workflow run ci.yml --ref refs/heads/$node
workflow run ci.yml --ref refs/heads/$desktop" ] || fail "each release branch gets a dispatch of ci.yml: $(cat "$work/log")"
run "[{\"headBranchName\":\"release-please--branches--main\"}]"
[ "$status" -eq 0 ] && [ -n "$(cat "$work/log")" ] || fail "the branch of a single-package release is a release branch: $status $output"
run "[{\"headBranchName\":\"$node\"},{\"headBranchName\":\"$desktop\"}]" "FAKE_FAIL=$node"
[ "$status" -ne 0 ] || fail "a dispatch that fails must fail the job"
case "$(cat "$work/log")" in *"--ref refs/heads/$desktop"*) ;; *) fail "a failing dispatch keeps the next branch from being tried: $(cat "$work/log")" ;; esac
run "[{\"headBranchName\":\"main\"},{\"headBranchName\":\"$node\"}]"
[ "$status" -ne 0 ] || fail "a branch that is not a release branch must fail the job"
case "$(cat "$work/log")" in *"--ref refs/heads/main"*) fail "ci.yml was run on a branch that is not a release branch" ;; esac
case "$(cat "$work/log")" in *"--ref refs/heads/$node"*) ;; *) fail "a bad branch keeps the release branch after it from being tried" ;; esac
for bad in "release-please--branches--main--components--Agency" "release-please--branches--main--components--a;b" "x-release-please--branches--main" "release-please--branches--main--components--"; do
  run "[{\"headBranchName\":\"$bad\"}]"
  { [ "$status" -ne 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a release branch: $status $(cat "$work/log")"
done
run "[]"
[ "$status" -ne 0 ] || fail "no release pull request must fail the job, not pass quietly"
[ "$failures" -eq 0 ] && echo "release checks job: ok"
exit "$failures"
