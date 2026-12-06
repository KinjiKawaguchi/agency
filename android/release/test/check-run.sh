#!/usr/bin/env bash
# Tests android/release/check-run.sh against a stand-in for gh: only a run of this repository's main, of release-please.yml
# or release-android.yml, started by a push or by hand, may go to Play, and each other kind of run has a case that is refused.
#
#   android/release/test/check-run.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
script="$here/../check-run.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }
mkdir -p "$work/bin" "$work/state"
cp "$here/run-fakes/gh" "$work/bin/gh"

# check <path> <branch> <event> <head repository> <repository>: sets status and output
check() {
  local lines
  lines="$(printf '%s\n%s\n%s\n%s\n%s' "$1" "$2" "$3" "$4" "$5")"
  set +e
  output="$(env PATH="$work/bin:$PATH" FAKE_STATE="$work/state" FAKE_RUN="$lines" GH_REPO=acme/app "$script" 4711 2>&1)"
  status=$?
  set -e
}
please=.github/workflows/release-please.yml
android=.github/workflows/release-android.yml

check "$please" main push acme/app acme/app
expect "the release-please run of main passes" "$status" 0
mentions "and says which run it took" "run 4711" "$output"
check "$android" main workflow_dispatch acme/app acme/app
expect "a hand-started release-android run of main passes" "$status" 0
check "$android" main push acme/app acme/app
expect "a release-android run started by a push passes" "$status" 0

check "$android" main pull_request acme/app acme/app
expect "a pull request's run is refused" "$status" 1
mentions "and says why" "started by 'pull_request'" "$output"
check "$android" main schedule acme/app acme/app
expect "a run of a schedule is refused" "$status" 1
check "$android" train/x workflow_dispatch acme/app acme/app
expect "a run of another branch is refused" "$status" 1
mentions "and names the branch" "'train/x'" "$output"
check "$android" mainline workflow_dispatch acme/app acme/app
expect "a branch that only starts like main is refused" "$status" 1
check .github/workflows/other.yml main push acme/app acme/app
expect "a run of another workflow is refused" "$status" 1
mentions "and names it" "other.yml" "$output"
check ".github/workflows/release-android.yml@refs/tags/v1" main push acme/app acme/app
expect "a path that only starts like a workflow's is refused" "$status" 1
check "$please@refs/tags/v1" main push acme/app acme/app
expect "a release-please path that only starts like the workflow's is refused" "$status" 1
check "$android" main push someone/else acme/app
expect "a run of another repository's code is refused" "$status" 1
mentions "and names it" "someone/else" "$output"
check "$android" main push acme/app someone/else
expect "a run that belongs to another repository is refused" "$status" 1
check "$android" main push null acme/app
expect "a run with no head repository is refused" "$status" 1

set +e
output="$(env PATH="$work/bin:$PATH" FAKE_STATE="$work/state" FAKE_RUN=unreadable GH_REPO=acme/app "$script" 4711 2>&1)"
status=$?
set -e
expect "a run that cannot be read is refused" "$status" 1
set +e
output="$(env PATH="$work/bin:$PATH" FAKE_STATE="$work/state" FAKE_RUN=x GH_REPO=acme/app "$script" 4711 2>&1)"
status=$?
set -e
expect "an answer of the wrong length is refused" "$status" 1
mentions "and says it was not read" "could not be read" "$output"
set +e
output="$(env PATH="$work/bin:$PATH" FAKE_STATE="$work/state" FAKE_RUN="$please" GH_REPO=acme/app "$script" '47 11' 2>&1)"
status=$?
set -e
expect "a run id that is not a number is a usage error" "$status" 2
set +e
output="$(env PATH="$work/bin:$PATH" FAKE_STATE="$work/state" FAKE_RUN="$please" "$script" 4711 2>&1)"
status=$?
set -e
expect "no repository is a usage error" "$status" 2
expect "the run of this repository is the one asked for" "$(grep -c 'repos/acme/app/actions/runs/4711' "$work/state/calls")" 15
echo "check-run: ok"
