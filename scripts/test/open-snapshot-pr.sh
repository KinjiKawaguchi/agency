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
  cp "${DROP_SCRIPT:-$PWD/scripts/release/drop-old-snapshots.sh}" "$work/clone/scripts/release/drop-old-snapshots.sh"
  git_as -C "$work/clone" add -A
  git_as -C "$work/clone" commit -q -m start
  git -C "$work/clone" push -q origin HEAD:main
}
# snapshot <tag>: what snapshot-data.sh leaves in the tree.
snapshot() { mkdir -p "$work/clone/testdata/releases/$1/data/alice" "$work/clone/testdata/releases/$1/client"; echo a > "$work/clone/testdata/releases/$1/data/alice/config.json"; echo c > "$work/clone/testdata/releases/$1/client/me.json"; }
# kept <tag>...: snapshots that are committed on main already (the remote has them too), as the releases before had left them.
kept() {
  local each
  for each in "$@"; do snapshot "$each"; done
  git_as -C "$work/clone" add -A
  git_as -C "$work/clone" commit -q -m "keep $*"
  git -C "$work/clone" push -q origin HEAD:main
}
branch_changes() { # <tag>: what the branch changes on main, as `A|D path` lines
  git -C "$work/remote.git" diff --no-renames --name-status main "refs/heads/test/keep-data-$1" | sort | tr '\t\n' '  '
}
run() { # <tag>
  status=0
  output="$(cd "$work/clone" && PATH="$fakes:$PATH" FAKE_STATE="$work/state" FAKE_PR_FAILS_ONCE="${FAKE_PR_FAILS_ONCE:-}" GITHUB_OUTPUT="$work/state/output" GH_TOKEN=secret-token-value GH_REPO=o/r scripts/release/open-snapshot-pr.sh "$1" 2>&1)" || status=$?
}
created() { cat "$work/state/created" 2>/dev/null || true; }
told() { cat "$work/state/output" 2>/dev/null || true; }

fresh; snapshot v0.8.0; run v0.8.0
[ "$status" -eq 0 ] || fail "a new snapshot: wanted success, got $status: $output"
case "$(created)" in *"--label fix-main"*) ;; *) fail "the pull request is not opened with fix-main: $(created)" ;; esac
case "$(created)" in *"--title test: keep the data of v0.8.0"*"--head test/keep-data-v0.8.0"*|*"--head test/keep-data-v0.8.0"*"--title test: keep the data of v0.8.0"*) ;; *) fail "the title or the branch is wrong: $(created)" ;; esac
case "$(created)" in *"--base main"*) ;; *) fail "the pull request is not against main: $(created)" ;; esac
git -C "$work/remote.git" rev-parse --verify -q refs/heads/test/keep-data-v0.8.0 >/dev/null || fail "the branch was not pushed"
[ "$(told)" = "branch=test/keep-data-v0.8.0" ] || fail "the branch is not said to the job that runs pr.yml: '$(told)'"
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

# The snapshots the policy no longer keeps go in the same pull request: the newest minor release and the two before it stay.
fresh; kept v0.5.0 v0.6.0 v0.7.0 v0.8.0 v0.9.0; snapshot v0.10.0; run v0.10.0
[ "$status" -eq 0 ] || fail "a snapshot that makes three releases old: wanted success, got $status: $output"
expected="A testdata/releases/v0.10.0/client/me.json A testdata/releases/v0.10.0/data/alice/config.json D testdata/releases/v0.5.0/client/me.json D testdata/releases/v0.5.0/data/alice/config.json D testdata/releases/v0.6.0/client/me.json D testdata/releases/v0.6.0/data/alice/config.json D testdata/releases/v0.7.0/client/me.json D testdata/releases/v0.7.0/data/alice/config.json "
[ "$(branch_changes v0.10.0)" = "$expected" ] || fail "the branch does not add the new snapshot and drop the three oldest: $(branch_changes v0.10.0)"
[ "$(git -C "$work/remote.git" log -1 --format=%s refs/heads/test/keep-data-v0.10.0)" = "test: keep the data of v0.10.0" ] || fail "the drop changed the title of the commit"
case "$(git -C "$work/remote.git" log -1 --format=%b refs/heads/test/keep-data-v0.10.0)" in *"v0.5.0 v0.6.0 v0.7.0"*) ;; *) fail "the commit does not name what it drops" ;; esac
case "$(created)" in *"drops the snapshots"*|*"Each release also drops"*) ;; *) fail "the pull request does not say that it drops: $(created)" ;; esac

# A patch release's directory of a kept minor release stays, and the next minor release drops the whole minor one it makes the third back.
fresh; kept v0.7.0 v0.7.1 v0.8.0 v0.9.0; snapshot v0.10.0; run v0.10.0
[ "$(branch_changes v0.10.0)" = "A testdata/releases/v0.10.0/client/me.json A testdata/releases/v0.10.0/data/alice/config.json D testdata/releases/v0.7.0/client/me.json D testdata/releases/v0.7.0/data/alice/config.json D testdata/releases/v0.7.1/client/me.json D testdata/releases/v0.7.1/data/alice/config.json " ] || fail "the patch releases of a minor release that is dropped are not dropped with it: $(branch_changes v0.10.0)"
fresh; kept v0.8.0 v0.9.0 v0.9.1; snapshot v0.9.2; run v0.9.2
[ "$(branch_changes v0.9.2)" = "A testdata/releases/v0.9.2/client/me.json A testdata/releases/v0.9.2/data/alice/config.json " ] || fail "a patch release dropped something: $(branch_changes v0.9.2)"
fresh; kept v0.10.0; snapshot v0.10.1; run v0.10.1
[ "$(branch_changes v0.10.1)" = "A testdata/releases/v0.10.1/client/me.json A testdata/releases/v0.10.1/data/alice/config.json " ] || fail "fewer than three minor releases kept dropped something: $(branch_changes v0.10.1)"

# A minor release is matched whole (v0.1.0 is no part of v0.10), and a directory that is no release is left where it is.
fresh; kept v0.1.0 v0.8.0 v0.9.0; mkdir -p "$work/clone/testdata/releases/notes"; echo n > "$work/clone/testdata/releases/notes/README"; git_as -C "$work/clone" add -A; git_as -C "$work/clone" commit -q -m notes; git -C "$work/clone" push -q origin HEAD:main; snapshot v0.10.0; run v0.10.0
[ "$(branch_changes v0.10.0)" = "A testdata/releases/v0.10.0/client/me.json A testdata/releases/v0.10.0/data/alice/config.json D testdata/releases/v0.1.0/client/me.json D testdata/releases/v0.1.0/data/alice/config.json " ] || fail "v0.1.0 was taken for part of v0.10, or a directory that is no release was dropped: $(branch_changes v0.10.0)"

# Nothing new is no drop either: a pull request that only removes would say it keeps the data of a tag.
fresh; kept v0.5.0 v0.6.0 v0.7.0 v0.8.0 v0.9.0 v0.10.0; run v0.10.0
[ "$status" -eq 0 ] && [ -z "$(created)" ] || fail "a snapshot that is kept already opened a pull request to drop: $status '$(created)'"

# A rerun finishes what a run that stopped half way began: the push is made once, the pull request and the run are made when missing.
fresh; snapshot v0.8.0; FAKE_PR_FAILS_ONCE=1 run v0.8.0
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "the first run, whose pull request could not be made, should fail with none made: $status '$(created)'"
run v0.8.0
[ "$status" -eq 0 ] || fail "the rerun after a pull request that could not be made: wanted success, got $status: $output"
[ -n "$(created)" ] || fail "the rerun does not make the pull request when the branch exists and has none"
[ "$(told)" = "branch=test/keep-data-v0.8.0" ] || fail "the rerun does not say the branch to the job that runs pr.yml: '$(told)'"
[ "$(grep -c ' push ' "$work/state/git-calls")" -eq 1 ] || fail "the branch was pushed again: $(grep ' push ' "$work/state/git-calls")"

fresh; snapshot v0.8.0; run v0.8.0; run v0.8.0
[ "$status" -eq 0 ] && [ "$(grep -c . "$work/state/prs")" -eq 1 ] || fail "a second run of a finished snapshot made another pull request: $status"
[ "$(told)" = "$(printf 'branch=test/keep-data-v0.8.0\nbranch=test/keep-data-v0.8.0')" ] || fail "a second run does not say the branch again, so a missing run of pr.yml would never be made: '$(told)'"

fresh; run v0.8.0
[ "$status" -eq 0 ] && [ -z "$(created)" ] && [ -z "$(told)" ] || fail "nothing new: wanted success, no pull request and no branch told, got $status and '$(created)' '$(told)': $output"
git -C "$work/remote.git" rev-parse --verify -q refs/heads/test/keep-data-v0.8.0 >/dev/null && fail "nothing new pushed a branch"

# The branch and its pull request exist: nothing is made again, and the branch is said, so that the job that runs pr.yml makes a missing run.
fresh; snapshot v0.8.0; git -C "$work/clone" push -q origin HEAD:refs/heads/test/keep-data-v0.8.0; echo pr > "$work/state/prs"; run v0.8.0
if [ "$status" -ne 0 ] || [ -n "$(created)" ] || [ "$(told)" != "branch=test/keep-data-v0.8.0" ]; then fail "a finished snapshot: wanted success, nothing made and the branch said, got $status, '$(created)', '$(told)': $output"; fi

# A remote that cannot be asked is an error, not "no such branch": the push must not be made over a branch that may exist.
fresh; snapshot v0.8.0; git -C "$work/clone" remote set-url origin "$work/missing.git"; run v0.8.0
if [ "$status" -eq 0 ] || [ -n "$(created)" ] || grep -q ' push ' "$work/state/git-calls" 2>/dev/null; then fail "an unreachable remote was taken for no branch: $status"; fi

fresh; snapshot v0.8.0; run "v0.8.0; rm -rf x"
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "a tag that is not vX.Y.Z was taken: $status"
fresh; snapshot v0.8.0; run apple-v1.0.0
[ "$status" -ne 0 ] && [ -z "$(created)" ] || fail "the tag of another artifact was taken: $status"

[ "$failures" -eq 0 ] && echo "open-snapshot-pr: ok"
exit "$failures"
