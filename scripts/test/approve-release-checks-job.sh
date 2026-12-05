#!/usr/bin/env bash
# Runs the script of approve-release-checks.yml (taken from the workflow file as it is) with a stand-in for gh: the held ci.yml run (the
# pull_request event, action_required) of a release branch's newest commit is approved, and nothing else is: not a run that is no longer
# held, not one of another commit, event, workflow or repository, not a branch that is not a release branch, and a failure to read or to
# approve fails the job.
set -euo pipefail
cd "$(dirname "$0")/../.."
workflow=.github/workflows/approve-release-checks.yml
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/runs"

# The job's run script: the lines after `run: |` of its step, up to the next line at a lower indent.
awk '
  /^  approve:/ { job = 1; next }
  job && /^  [A-Za-z_-]+:/ { exit }
  job && /^        run: \|/ { grab = 1; next }
  grab && /^          / { sub(/^          /, ""); print; next }
  grab { exit }
' "$workflow" > "$work/job.sh"
[ -s "$work/job.sh" ] || { echo "could not find the run script of the 'approve' job" >&2; exit 1; }

cat > "$work/bin/gh" <<'GH'
#!/bin/bash
# api repos/o/r/git/ref/heads/<branch> --jq .object.sha: the newest commit, "sha-<branch>" (FAKE_NEWEST says another; fails for FAKE_NO_REF).
# api repos/o/r/actions/runs/<id>: the file runs/<id>.json of the test, as the API answers (fails for an id in FAKE_NO_RUN).
# api -X POST repos/o/r/actions/runs/<id>/approve: noted; fails for an id in FAKE_FAIL.
[ "$1" = api ] || { echo "gh stand-in: unexpected $*" >&2; exit 64; }
echo "$*" >> "$FAKE_LOG"
case "$*" in
  *"-X POST "*"/approve")
    id="${*%/approve}"; id="${id##*/}"
    case " ${FAKE_FAIL:-} " in *" $id "*) echo "gh: HTTP 403" >&2; exit 1 ;; esac
    echo POST >> "$FAKE_LOG.posts" ;;
  *"/git/ref/heads/"*) branch="${2##*/}"
    [ -z "${FAKE_NO_REF:-}" ] || { echo "gh: HTTP 404" >&2; exit 1; }
    echo "${FAKE_NEWEST:-sha-$branch}" ;;
  *"/actions/runs/"*) id="${2##*/}"
    case " ${FAKE_NO_RUN:-} " in *" $id "*) echo "gh: HTTP 404" >&2; exit 1 ;; esac
    cat "$FAKE_DIR/runs/$id.json" ;;
  *) echo "gh stand-in: unexpected $*" >&2; exit 64 ;;
esac
GH
chmod +x "$work/bin/gh"

failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
node="release-please--branches--main--components--agency"
# run <branch> <sha> [NAME=value ...]: the job, for the run 11 of the branch's commit.
run() {
  : > "$work/log"
  : > "$work/log.posts"
  status=0
  output="$(env PATH="$work/bin:$PATH" FAKE_LOG="$work/log" FAKE_DIR="$work" GH_TOKEN=x GH_REPO=o/r RUN_ID=11 BRANCH="$1" SHA="$2" EVENT_CONCLUSION=action_required EVENT_EVENT=pull_request EVENT_REPOSITORY=o/r "${@:3}" bash -eo pipefail "$work/job.sh" 2>&1)" || status=$?
}
approved() { wc -l < "$work/log.posts" | tr -d ' '; }
# the_run <status> <conclusion|null> [name [event [commit [repository [path]]]]]: what the API answers for the run 11.
the_run() {
  local conclusion="\"$2\""
  [ "$2" = null ] && conclusion=null
  printf '{"id":11,"name":"%s","path":"%s","status":"%s","conclusion":%s,"event":"%s","head_sha":"%s","head_repository":{"full_name":"%s"}}' \
    "${3:-ci}" "${7:-.github/workflows/ci.yml}" "$1" "$conclusion" "${4:-pull_request}" "${5:-sha-$node}" "${6:-o/r}" > "$work/runs/11.json"
}

the_run completed action_required
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ] && grep -q "actions/runs/11/approve" "$work/log"; } || fail "the held run of the newest commit is approved: $status $output $(cat "$work/log")"
# What the event says about the run is printed and decides nothing: the run is decided from the API's answer.
grep -q "as the event says: conclusion 'action_required', event 'pull_request', repository 'o/r'" <<<"$output" || fail "the event's words are not printed: $output"
run "$node" "sha-$node" EVENT_CONCLUSION=success EVENT_EVENT=push EVENT_REPOSITORY=fork/r
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ]; } || fail "the event's own words stop the approval of a run the API says is held: $status $output"
for branch in release-please--branches--main release-please--branches--main--components--desktop release-please--branches--main--components--apple; do
  the_run completed action_required ci pull_request "sha-$branch"
  run "$branch" "sha-$branch"
  { [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ]; } || fail "$branch is a release branch: $status $output"
done

# The run of pr.yml is held and approved just as the run of ci.yml is, and a pr named run of another file is not.
the_run completed action_required pr pull_request "sha-$node" o/r .github/workflows/pr.yml
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 1 ]; } || fail "the held run of pr.yml is not approved: $status $output"
the_run completed action_required pr pull_request "sha-$node" o/r .github/workflows/other.yml
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run named pr of another file is approved: $status $output"
# The name and the file go together: ci with the file of pr.yml and pr with the file of ci.yml are neither.
the_run completed action_required ci pull_request "sha-$node" o/r .github/workflows/pr.yml
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run named ci of the file pr.yml is approved: $status $output"
the_run completed action_required pr pull_request "sha-$node" o/r .github/workflows/ci.yml
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run named pr of the file ci.yml is approved: $status $output"

the_run completed action_required
for bad in main feat/x "release-please--branches--main--components--Agency" "release-please--branches--main--components--a;b" "x-release-please--branches--main" "release-please--branches--main--components--" "release-please--branches--main--components--agency/x" "release-please--branches--main-extra"; do
  run "$bad" "sha-$node"
  { [ "$status" -eq 0 ] && [ -z "$(cat "$work/log")" ]; } || fail "'$bad' is taken for a release branch, or asked about: $status $(cat "$work/log")"
done

run "$node" "sha-$node" FAKE_NEWEST=sha-newer
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of a commit that is no longer the branch's newest is approved: $status $output"
grep -q "actions/runs/11" "$work/log" && fail "the run was read although the branch has moved on"

for state in "completed success" "completed failure" "in_progress null" "queued null" "completed cancelled"; do
  the_run "${state% *}" "${state#* }"
  run "$node" "sha-$node"
  { [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that is '$state' is approved: $status $output"
done
the_run completed action_required ci push
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another event is approved: $status $output"
the_run completed action_required sbom
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of another workflow is approved: $status $output"
# The name of a workflow is not unique: another file can be named ci too, and its held run is not ci.yml's.
the_run completed action_required ci pull_request "sha-$node" o/r .github/workflows/other.yml
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run named ci of another file is approved: $status $output"
the_run completed action_required ci pull_request sha-older
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "the answer is of another commit than the event said and it is approved: $status $output"
# The repository of the run decides, and nothing else of it: the run is held, of ci.yml, of the pull_request event and of the commit the event named, and only its
# repository differs. It must be this repository's exactly: a look-alike name, another case and a repository that is gone are not.
for other in fork/r o/rr O/R x/o/r; do
  the_run completed action_required ci pull_request "sha-$node" "$other"
  run "$node" "sha-$node"
  { [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run of the repository '$other' is approved: $status $output"
done
printf '{"id":11,"name":"ci","path":".github/workflows/ci.yml","status":"completed","conclusion":"action_required","event":"pull_request","head_sha":"sha-%s","head_repository":null}' "$node" > "$work/runs/11.json"
run "$node" "sha-$node"
{ [ "$status" -eq 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run whose repository is gone is approved: $status $output"

the_run completed action_required
run "$node" "sha-$node" FAKE_FAIL=11
{ [ "$status" -ne 0 ] && grep -q "could not approve" <<<"$output"; } || fail "an approval that fails must fail the job: $status $output"
run "$node" "sha-$node" FAKE_NO_REF=1
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a branch that cannot be read must fail the job: $status $output"
run "$node" "sha-$node" FAKE_NO_RUN=11
{ [ "$status" -ne 0 ] && [ "$(approved)" -eq 0 ]; } || fail "a run that cannot be read must fail the job: $status $output"

[ "$failures" -eq 0 ] && echo "approve release checks job: ok"
exit "$failures"
