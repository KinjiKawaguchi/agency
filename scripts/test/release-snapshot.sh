#!/bin/bash
# Tests scripts/ci/check-release-snapshot.sh in throwaway repositories: it passes when the newest release has its
# kept data and answers, fails and names the tag when either is missing, takes the newest by number, and reads
# only the node's own tags.
#
#   scripts/test/release-snapshot.sh
#
# CHECK_SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
check_script="${CHECK_SCRIPT:-$PWD/scripts/ci/check-release-snapshot.sh}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }

# fresh: an empty repository with one commit, in $work/repo. keep <tag> [part...]: its kept parts (both when none is named).
fresh() {
  rm -rf "$work/repo"
  git init -q "$work/repo"
  git -C "$work/repo" -c user.name=t -c user.email=t@invalid commit -q --allow-empty -m start
}
tag() { git -C "$work/repo" tag "$1"; }
keep() {
  local name="$1"; shift
  for part in "${@:-data client}"; do
    for each in $part; do mkdir -p "$work/repo/testdata/releases/$name/$each"; done
  done
}
run() { status=0; output="$("$check_script" "$work/repo" 2>&1)" || status=$?; }
passes() { run; [ "$status" -eq 0 ] || fail "$1: wanted a pass, got $status: $output"; }
refuses() { # <what> <text the output must hold>
  run
  [ "$status" -eq 1 ] || fail "$1: wanted a refusal, got $status: $output"
  case "$output" in *"$2"*) ;; *) fail "$1: the output does not hold '$2': $output" ;; esac
}

fresh; passes "a repository with no tag"
fresh; tag v0.1.0; keep v0.1.0; passes "the newest release is kept"
fresh; tag v0.1.0; refuses "the newest release is not kept" "testdata/releases/v0.1.0/data"
fresh; tag v0.1.0; keep v0.1.0 data; refuses "its answers are not kept" "testdata/releases/v0.1.0/client"
fresh; tag v0.1.0; keep v0.1.0 client; refuses "its data is not kept" "testdata/releases/v0.1.0/data"
fresh; tag v0.1.0; tag v0.2.0; keep v0.1.0; refuses "only an older release is kept" "v0.2.0"
fresh; tag v0.1.0; tag v0.2.0; keep v0.2.0; passes "an older release is not kept, the newest is"
fresh; tag v0.9.0; tag v0.10.0; keep v0.9.0; refuses "the newest is the highest by number, not by text" "testdata/releases/v0.10.0"
fresh; tag v0.1.0; keep v0.1.0; tag apple-v9.0.0; tag v0.2.0-rc.1; tag v0.2; tag android-v1.0.0; passes "the tags of other artifacts and pre-releases are not releases of the node"
fresh; tag v0.1.0; keep v0.1.0; mkdir -p "$work/repo/testdata/releases/v0.2.0/data"; tag v0.2.0; refuses "one part of two is not enough" "testdata/releases/v0.2.0/client"
refuses_message() { run; case "$output" in *"scripts/release/snapshot-data.sh v0.2.0"*) ;; *) fail "the output does not say which command keeps it: $output" ;; esac; }
fresh; tag v0.1.0; tag v0.2.0; refuses_message

[ "$failures" -eq 0 ] && echo "release-snapshot: ok"
exit "$failures"
