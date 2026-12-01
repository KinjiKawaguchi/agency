#!/bin/bash
# Tests scripts/release/resolve-ref.sh against real git repositories: a tag on main resolves to its commit; a branch of the
# name of the tag, a tag on a commit that main does not hold, a checkout that is not at the tag, and a bad name are refused.
#
#   scripts/test/resolve-ref.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
script="$PWD/scripts/release/resolve-ref.sh"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fail() { echo "FAIL: $*" >&2; exit 1; }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }
mentions() { case "$3" in *"$2"*) ;; *) fail "$1: the output does not say '$2': $3" ;; esac; }

git init -q -b main "$work/repo"
cd "$work/repo"
git config user.email t@example.com
git config user.name t
git config commit.gpgsign false
git config tag.gpgsign false
commit() { git commit -q --allow-empty -m "$1"; git rev-parse HEAD; }
main1="$(commit one)"
main2="$(commit two)"
git update-ref refs/remotes/origin/main "$main2"
git switch -q -c side "$main1"
side="$(commit side)"
git switch -q main

run() { # run <tag...>: the script's output and status in the repository as it is
  set +e
  output="$("$script" "$@" 2>&1)"
  status=$?
  set -e
}

git tag v1.0.0 "$main1"
git checkout -q --detach "$main1"
run v1.0.0
expect "a tag on main, checked out, resolves" "$status" 0
expect "to its commit" "$output" "sha=$main1"

run
expect "no tag resolves to the commit that is checked out" "$output" "sha=$main1"

git tag -a v1.1.0 -m annotated "$main2"
git checkout -q --detach "$main2"
run v1.1.0
expect "an annotated tag resolves" "$status" 0
expect "to the commit it points at" "$output" "sha=$main2"

# A branch of the name of the tag, on another commit: the tag is the one that counts.
git branch v1.2.0 "$side"
git tag v1.2.0 "$main1"
git checkout -q --detach "$main1"
run v1.2.0
expect "a tag whose name a branch also has resolves to the tag" "$output" "sha=$main1"
git checkout -q --detach "$side"
run v1.2.0
expect "a checkout of the branch of that name is refused" "$status" 1
mentions "it says the checkout is not at the tag" "not at the commit of the tag v1.2.0" "$output"

# A branch of the name of a tag that does not exist is not the tag: it is on main here, and still refused.
git branch v2.0.0 "$main1"
git checkout -q --detach "$main1"
run v2.0.0
expect "a branch with the name of a tag that does not exist is refused" "$status" 1
mentions "it says there is no tag" "there is no tag v2.0.0" "$output"

git tag v1.3.0 "$side"
git checkout -q --detach "$side"
run v1.3.0
expect "a tag on a commit that main does not hold is refused" "$status" 1
mentions "it says the commit is not on main" "is not on main" "$output"

run v9.9.9
expect "a tag that does not exist is refused" "$status" 1
mentions "it says there is no tag" "there is no tag v9.9.9" "$output"

for bad in 'v1;x' '../v1' 'refs/tags/v1.0.0' '-v1' 'v 1'; do
  run "$bad"
  expect "the name '$bad' is refused" "$status" 1
  mentions "'$bad' is not a tag name" "is not a tag name" "$output"
done

git checkout -q --detach "$main1"
git update-ref -d refs/remotes/origin/main
run v1.0.0
expect "a checkout with no origin/main is refused" "$status" 1
mentions "it says origin/main is missing" "has no origin/main" "$output"
echo "resolve-ref: ok"
