#!/bin/bash
# Tests scripts/check-vectors-append-only.sh in a throwaway repository: a base branch with a vectors file and a
# release file, and a topic branch that changes them in one way each time.
#
#   scripts/test/vectors-append-only.sh
#
# CHECK_SCRIPT names the script to test instead of the real one, so that a mutated copy can be tried.
set -euo pipefail
cd "$(dirname "$0")/../.."
check_script="${CHECK_SCRIPT:-$PWD/scripts/check-vectors-append-only.sh}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }

base_vectors='{
  "canonical": [{"name": "first", "canonical": "{}"}, {"name": "second", "canonical": "{\"a\":1}"}],
  "envelope": {"canonical": "{\"x\":1}", "signature": "aa"},
  "org": {"canonical": "{\"o\":1}", "signature": "bb"},
  "seed": "0909"
}'

# fresh_repo: a repository whose main holds the vectors, a release file, and an old correction. RELEASE_TAGS names
# release directories (`v0.1.0 v0.2.0`) that main also holds, each with two files.
fresh_repo() {
  repo="$work/repo"
  rm -rf "$repo"
  mkdir -p "$repo/scripts" "$repo/testdata/releases"
  cp "$check_script" "$repo/scripts/check-vectors-append-only.sh"
  cd "$repo"
  git init -q -b main
  git config user.email t@example.test
  git config user.name t
  git config commit.gpgsign false
  printf '%s\n' "$base_vectors" > testdata/vectors.json
  printf 'frozen\n' > testdata/releases/0.1.0.json
  for tag in ${RELEASE_TAGS:-}; do add_release "$tag"; done
  printf '# corrections\nseed: the seed was written with a typo\n' > testdata/vectors-changed.txt
  git add -A && git commit -qm "chore: base"
  git switch -q -c topic
}
commit_topic() { git add -A && git commit -qm "chore: topic"; }

# add_release <tag>: a release directory of two files, one of them in a sub-directory.
add_release() {
  mkdir -p "testdata/releases/$1/data"
  printf '%s client\n' "$1" > "testdata/releases/$1/client.json"
  printf '%s data\n' "$1" > "testdata/releases/$1/data/node.json"
}

# vectors <jq filter>: rewrites the vectors file with a jq filter.
vectors() { jq "$1" testdata/vectors.json > "$work/v.json" && mv "$work/v.json" testdata/vectors.json; }

# check: runs the script against main, and sets status and output.
check() {
  set +e
  output="$(scripts/check-vectors-append-only.sh main 2>&1)"
  status=$?
  set -e
}
passes() { check; expect "$1: exit status" "$status" 0; }
fails() { # fails <what> <text the output must hold>
  check
  expect "$1: exit status" "$status" 1
  case "$output" in *"$2"*) ;; *) fail "$1: the output does not hold '$2': $output" ;; esac
}

fresh_repo; git commit -q --allow-empty -m "chore: nothing"
passes "an unchanged file passes"

fresh_repo; vectors '.newKind = {"canonical": "{}", "signature": "cc"}'; commit_topic
passes "a new entry passes"

fresh_repo; vectors '.canonical += [{"name": "third", "canonical": "{\"b\":2}"}]'; commit_topic
passes "an item added at the end of a list passes"

fresh_repo; vectors '.envelope.signature = "ff"'; commit_topic
fails "a changed entry fails" "Entry 'envelope' was changed"
case "$output" in *"signatures that exist already stop being valid"*) ;; *) fail "the output does not say old signatures would stop being valid: $output" ;; esac

fresh_repo; vectors 'del(.org)'; commit_topic
fails "a removed entry fails" "Entry 'org' was removed"

fresh_repo; vectors '.canonical[1].canonical = "{}"'; commit_topic
fails "a changed item of a list fails, and is named" "Entry 'canonical[1]' (second) was changed"

fresh_repo; vectors '.canonical |= [.[1], .[0]]'; commit_topic
fails "a reordered list fails" "was changed"

fresh_repo; vectors '.canonical |= .[:1]'; commit_topic
fails "a removed item of a list fails" "Entry 'canonical[1]' (second) was removed"

fresh_repo; vectors '.org.signature = "ff" | .envelope.signature = "ee"'; commit_topic
fails "every change is named, not only the first" "Entry 'org' was changed"
case "$output" in *"Entry 'envelope' was changed"*) ;; *) fail "the second change is not named: $output" ;; esac

fresh_repo; git rm -q testdata/vectors.json; commit_topic
fails "a deleted vectors file fails" "Entry 'org' was removed"

fresh_repo; git switch -q main; git rm -q testdata/vectors.json; git commit -qm "chore: no vectors"; git switch -q topic
git rebase -q main; printf '%s\n' "$base_vectors" > testdata/vectors.json; commit_topic
passes "a vectors file that the base does not have passes"

# Corrections.
fresh_repo; vectors '.envelope.signature = "ff"'; printf 'envelope: the signature was made over the wrong body\n' >> testdata/vectors-changed.txt; commit_topic
passes "a listed correction passes"
case "$output" in *"envelope was changed, as testdata/vectors-changed.txt allows"*) ;; *) fail "the output does not say the correction allowed it: $output" ;; esac

fresh_repo; vectors '.envelope.signature = "ff" | .org.signature = "ee"'; printf 'envelope: a typo\n' >> testdata/vectors-changed.txt; commit_topic
fails "a correction allows the entry it names and no other" "Entry 'org' was changed"

fresh_repo; vectors '.seed = "0a0a"'; commit_topic
fails "a correction that main already lists allows nothing new" "Entry 'seed' was changed"

fresh_repo; vectors '.canonical[1].canonical = "{}"'; printf 'canonical[1]: the second case was wrong\n' >> testdata/vectors-changed.txt; commit_topic
passes "an item of a list is corrected by its index"

fresh_repo; vectors '.envelope.signature = "ff"'; printf 'envelope:\n' >> testdata/vectors-changed.txt; commit_topic
fails "a correction with no reason fails" "needs one line per correction"

fresh_repo; vectors '.envelope.signature = "ff"'; printf 'envelope\n' >> testdata/vectors-changed.txt; commit_topic
fails "a line with no colon fails" "needs one line per correction"

# Releases.
fresh_repo; printf 'another\n' > testdata/releases/0.2.0.json; commit_topic
passes "a new release file passes"

fresh_repo; printf 'edited\n' > testdata/releases/0.1.0.json; commit_topic
fails "a changed release file fails" "Entry 'testdata/releases/0.1.0.json' was changed"

fresh_repo; git rm -q testdata/releases/0.1.0.json; commit_topic
fails "a removed release file fails" "Entry 'testdata/releases/0.1.0.json' was removed"

fresh_repo; printf 'edited\n' > testdata/releases/0.1.0.json; printf 'testdata/releases/0.1.0.json: it was written for the wrong release\n' >> testdata/vectors-changed.txt; commit_topic
passes "a listed correction of a release file passes"

# A release's drop: every file of the oldest `vX.Y.Z` directory (and of each older one) goes, and at least three
# such directories are left. Any other removal under testdata/releases/ needs its line, as above.
drop() { git rm -q -r "testdata/releases/$1"; }

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0" fresh_repo; drop v0.1.0; commit_topic
passes "the oldest release directory dropped whole, with three left, passes"
case "$output" in *"testdata/releases/v0.1.0 was dropped whole"*) ;; *) fail "the output does not say that v0.1.0 was dropped whole: $output" ;; esac

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0 v0.5.0" fresh_repo; drop v0.1.0; drop v0.2.0; commit_topic
passes "the two oldest release directories dropped whole, with three left, pass"
case "$output" in *"testdata/releases/v0.2.0 was dropped whole"*) ;; *) fail "the output does not say that v0.2.0 was dropped whole: $output" ;; esac

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0" fresh_repo; drop v0.2.0; commit_topic
fails "a release directory that is not the oldest needs its lines" "Entry 'testdata/releases/v0.2.0/client.json' was removed"

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0" fresh_repo; drop v0.1.0; commit_topic
fails "a drop that leaves two release directories needs its lines" "Entry 'testdata/releases/v0.1.0/client.json' was removed"

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0" fresh_repo; git rm -q testdata/releases/v0.1.0/client.json; commit_topic
fails "a drop that leaves a file of the directory needs its lines" "Entry 'testdata/releases/v0.1.0/client.json' was removed"
case "$output" in *"Entry 'testdata/releases/v0.1.0/data/node.json'"*) fail "a file that stays is named: $output" ;; esac

RELEASE_TAGS="v0.9.0 v0.10.0 v0.11.0 v0.12.0" fresh_repo; drop v0.9.0; commit_topic
passes "release directories are ordered by number: v0.9.0 is older than v0.10.0"

RELEASE_TAGS="v0.9.0 v0.10.0 v0.11.0 v0.12.0" fresh_repo; drop v0.10.0; commit_topic
fails "v0.10.0 is not the oldest, though it comes first as text" "Entry 'testdata/releases/v0.10.0/client.json' was removed"

RELEASE_TAGS="v0.1.0 v0.2.0" fresh_repo; add_release v0.3.0; add_release v0.4.0; drop v0.1.0; commit_topic
passes "the directories that the pull request adds count among those left"

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0" fresh_repo; drop v0.1.0; printf 'edited\n' > testdata/releases/v0.2.0/client.json; commit_topic
fails "a drop does not allow a change to a kept directory" "Entry 'testdata/releases/v0.2.0/client.json' was changed"
case "$output" in *"Entry 'testdata/releases/v0.1.0"*) fail "the dropped directory is named: $output" ;; esac

RELEASE_TAGS="v0.1.0 v0.2.0 v0.3.0 v0.4.0 v0.5.0" fresh_repo; drop v0.1.0; git rm -q testdata/releases/v0.2.0/client.json; commit_topic
fails "a drop of two directories takes only the one that is gone whole" "Entry 'testdata/releases/v0.2.0/client.json' was removed"
case "$output" in *"Entry 'testdata/releases/v0.1.0"*) fail "the directory that is gone whole is named: $output" ;; esac

RELEASE_TAGS="v-draft v0.1.0 v0.2.0 v0.3.0 v0.4.0" fresh_repo; drop v-draft; commit_topic
fails "a directory that is not named for a release is not a release's drop" "Entry 'testdata/releases/v-draft/client.json' was removed"

# The merge base: main moves on after the topic branch was made, and its changes are not the topic's.
fresh_repo
git switch -q main; vectors '.envelope.signature = "ff"'; git add -A; git commit -qm "chore: main changes an entry"; git switch -q topic
printf 'x\n' > unrelated.txt; commit_topic
passes "a change that is on main only is not the topic branch's"

[ "$failures" -eq 0 ] && echo "vectors-append-only: ok"
exit "$failures"
