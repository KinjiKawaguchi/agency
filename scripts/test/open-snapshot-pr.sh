#!/bin/bash
# Tests scripts/release/open-snapshot-pr.sh in a throwaway clone with a local remote and a stand-in for gh: a new
# snapshot is pushed to test/keep-data-<tag> and opened with the label fix-main; a snapshot that is kept already, or a
# branch that exists, opens nothing; only the snapshot's directory is committed; the token is written to no git file.
#
#   scripts/test/open-snapshot-pr.sh
#
# SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
script="${SCRIPT:-$PWD/scripts/release/open-snapshot-pr.sh}"
fakes="$PWD/scripts/test/snapshot-pr-fakes"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
git_as() { git -c user.name=t -c user.email=t@invalid "$@"; }

# fresh: a remote with one commit and a clone of it that holds the script, in $work/clone.
fresh() {
  rm -rf "$work/remote.git" "$work/clone" "$work/state"
  mkdir -p "$work/state"
  git init -q --bare -b main "$work/remote.git"
  git clone -q "$work/remote.git" "$work/clone" 2>/dev/null
  mkdir -p "$work/clone/scripts/release"
  cp "$script" "$work/clone/scripts/release/open-snapshot-pr.sh"
  git_as -C "$work/clone" add -A
  git_as -C "$work/clone" commit -q -m start
  git -C "$work/clone" push -q origin HEAD:main
}
# snapshot <tag>: what snapshot-data.sh leaves in the tree.
snapshot() { mkdir -p "$work/clone/testdata/releases/$1/data/alice" "$work/clone/testdata/releases/$1/client"; echo a > "$work/clone/testdata/releases/$1/data/alice/config.json"; echo c > "$work/clone/testdata/releases/$1/client/me.json"; }
run() { # <tag>
  status=0
  output="$(cd "$work/clone" && PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_NO_DISPATCH="${FAKE_NO_DISPATCH:-}" FAKE_PR_FAILS_ONCE="${FAKE_PR_FAILS_ONCE:-}" GH_TOKEN=secret-token-value GH_REPO=o/r scripts/release/open-snapshot-pr.sh "$1" 2>&1)" || status=$?
}
created() { cat "$work/state/created" 2>/dev/null || true; }
dispatched() { cat "$work/state/dispatched" 2>/dev/null || true; }

fresh; snapshot v0.8.0; run v0.8.0
[ "$status" -eq 0 ] || fail "a new snapshot: wanted success, got $status: $output"
case "$(created)" in *"--label fix-main"*) ;; *) fail "the pull request is not opened with fix-main: $(created)" ;; esac
case "$(created)" in *"--title test: keep the data of v0.8.0"*"--head test/keep-data-v0.8.0"*|*"--head test/keep-data-v0.8.0"*"--title test: keep the data of v0.8.0"*) ;; *) fail "the title or the branch is wrong: $(created)" ;; esac
case "$(created)" in *"--base main"*) ;; *) fail "the pull request is not against main: $(created)" ;; esac
git -C "$work/remote.git" rev-parse --verify -q refs/heads/test/keep-data-v0.8.0 >/dev/null || fail "the branch was not pushed"
[ "$(dispatched)" = "ci.yml --ref test/keep-data-v0.8.0" ] || fail "ci.yml is not run on the branch: '$(dispatched)'"
files="$(git -C "$work/remote.git" diff --name-only main refs/heads/test/keep-data-v0.8.0 | sort | tr '\n' ' ')"
[ "$files" = "testdata/releases/v0.8.0/client/me.json testdata/releases/v0.8.0/data/alice/config.json " ] || fail "the branch holds more or less than the snapshot: $files"
[ "$(git -C "$work/remote.git" log -1 --format=%s refs/heads/test/keep-data-v0.8.0)" = "test: keep the data of v0.8.0" ] || fail "the commit has another title"
if grep -rq secret-token-value "$work/clone/.git" "$work/remote.git"; then fail "the token is written in a git file"; fi
expected_header="AUTHORIZATION: basic $(printf 'x-access-token:%s' secret-token-value | base64 | tr -d '\n')"
case "$output" in *"::add-mask::${expected_header#AUTHORIZATION: basic }"*) ;; *) fail "the base64 of the token is not masked before the push: $output" ;; esac
grep -qF -- "-c http.extraheader=$expected_header push" "$work/state/git-calls" || fail "the push is not made with the token as a header: $(grep push "$work/state/git-calls" || true)"

fresh; snapshot v0.8.0; echo stray > "$work/clone/stray.txt"; run v0.8.0
files="$(git -C "$work/remote.git" diff --name-only main refs/heads/test/keep-data-v0.8.0 | grep -c stray || true)"
[ "$files" -eq 0 ] || fail "a file outside the snapshot was committed"

fresh; snapshot v0.8.0; FAKE_NO_DISPATCH=1 run v0.8.0
[ "$status" -ne 0 ] || fail "ci.yml could not be run: the run must fail, since the pull request would wait for checks that never come: $output"
case "$output" in *"::error::"*"reopen"*) ;; *) fail "a ci.yml that cannot be run does not say to reopen the pull request: $output" ;; esac
[ -n "$(created)" ] || fail "the pull request is made before ci.yml is run, so it exists when the run fails"

# A rerun finishes what a run that stopped half way began: the push is made once, the pull request and the run are made when missing.
fresh; snapshot v0.8.0; FAKE_PR_FAILS_ONCE=1 run v0.8.0
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "the first run, whose pull request could not be made, should fail with none made: $status '$(created)'"
run v0.8.0
[ "$status" -eq 0 ] || fail "the rerun after a pull request that could not be made: wanted success, got $status: $output"
[ -n "$(created)" ] || fail "the rerun does not make the pull request when the branch exists and has none"
[ "$(dispatched)" = "ci.yml --ref test/keep-data-v0.8.0" ] || fail "the rerun does not run ci.yml on the branch: '$(dispatched)'"
[ "$(grep -c ' push ' "$work/state/git-calls")" -eq 1 ] || fail "the branch was pushed again: $(grep ' push ' "$work/state/git-calls")"

fresh; snapshot v0.8.0; FAKE_NO_DISPATCH=1 run v0.8.0 || true
run v0.8.0
[ "$status" -eq 0 ] && [ -n "$(dispatched)" ] || fail "the rerun after a run of ci.yml that could not be made does not make it: $status '$(dispatched)' $output"
[ "$(grep -c . "$work/state/prs")" -eq 1 ] || fail "the rerun made a second pull request"

fresh; snapshot v0.8.0; run v0.8.0; run v0.8.0
[ "$status" -eq 0 ] && [ "$(grep -c . "$work/state/prs")" -eq 1 ] && [ "$(grep -c . "$work/state/runs")" -eq 1 ] || fail "a second run of a finished snapshot made more: $status"

fresh; run v0.8.0
[ "$status" -eq 0 ] && [ -z "$(created)" ] && [ -z "$(dispatched)" ] || fail "nothing new: wanted success, no pull request and no run, got $status and '$(created)': $output"
git -C "$work/remote.git" rev-parse --verify -q refs/heads/test/keep-data-v0.8.0 >/dev/null && fail "nothing new pushed a branch"

# The branch, its pull request and a run of ci.yml exist: nothing is made again.
fresh; snapshot v0.8.0; git -C "$work/clone" push -q origin HEAD:refs/heads/test/keep-data-v0.8.0; echo pr > "$work/state/prs"; echo run > "$work/state/runs"; run v0.8.0
if [ "$status" -ne 0 ] || [ -n "$(created)" ] || [ -n "$(dispatched)" ]; then fail "a finished snapshot: wanted success and nothing made, got $status, '$(created)', '$(dispatched)': $output"; fi

# A remote that cannot be asked is an error, not "no such branch": the push must not be made over a branch that may exist.
fresh; snapshot v0.8.0; git -C "$work/clone" remote set-url origin "$work/missing.git"; run v0.8.0
if [ "$status" -eq 0 ] || [ -n "$(created)" ] || grep -q ' push ' "$work/state/git-calls" 2>/dev/null; then fail "an unreachable remote was taken for no branch: $status"; fi

fresh; snapshot v0.8.0; run "v0.8.0; rm -rf x"
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "a tag that is not vX.Y.Z was taken: $status"
fresh; snapshot v0.8.0; run apple-v1.0.0
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "the tag of another artifact was taken: $status"

[ "$failures" -eq 0 ] && echo "open-snapshot-pr: ok"
exit "$failures"
