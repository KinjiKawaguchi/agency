#!/bin/bash
# Tests scripts/ci/cargo-test-retry.sh, scripts/ci/flaky-summary.sh and scripts/ci/mutants-in-diff.sh, against a stand-in for cargo.
set -euo pipefail
cd "$(dirname "$0")/../.."
fakes="$PWD/scripts/test/ci-fakes"
retry_script="$PWD/scripts/ci/cargo-test-retry.sh"
summary_script="$PWD/scripts/ci/flaky-summary.sh"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
failures=0
fail() { echo "FAIL: $*" >&2; failures=$((failures + 1)); }
expect() { [ "$2" = "$3" ] || fail "$1: got '$2', wanted '$3'"; }

# run <mode> [cargo test arguments]: sets status, and leaves the calls and the report in $work/state.
run() {
  rm -rf "$work/state"; mkdir -p "$work/state"
  FAKE_STATE="$work/state" FAKE_MODE="$1"; export FAKE_STATE FAKE_MODE
  shift
  set +e
  output="$(PATH="$fakes:$PATH" FLAKY_REPORT="$work/state/report" "$retry_script" "$@" 2>&1)"
  status=$?
  set -e
}
calls() { wc -l < "$work/state/calls" | tr -d ' '; }
report() { cat "$work/state/report" 2>/dev/null || true; }

run ok
expect "tests that pass need no retry and exit 0" "$status" 0
expect "cargo test runs once" "$(calls)" 1
expect "and records nothing" "$(report)" ""
expect "it runs every test of the workspace by default, without stopping at the first failure" "$(head -n 1 "$work/state/calls")" "test --no-fail-fast --workspace --locked"

run flaky
expect "tests that fail and then pass exit 0" "$status" 0
expect "cargo test runs twice" "$(calls)" 2
expect "the second run is of the failed tests only, and exactly" "$(sed -n 2p "$work/state/calls")" "test --no-fail-fast --workspace --locked -- --exact alpha::first beta::second"
expect "both are recorded as flaky" "$(report)" "$(printf 'rust: alpha::first\nrust: beta::second')"
case "$output" in *"passed on the retry"*) ;; *) fail "the output does not say they passed on the retry: $output" ;; esac

run fail
expect "tests that fail twice fail the run" "$status" 1
expect "cargo test runs twice" "$(calls)" 2
expect "and nothing is recorded as flaky" "$(report)" ""

run build
expect "a failure with no failing test fails at once, with cargo's status" "$status" 101
expect "without a retry" "$(calls)" 1
case "$output" in *"nothing to retry"*) ;; *) fail "the output does not say there was nothing to retry: $output" ;; esac

run flaky -p agency-node --locked
expect "cargo test arguments are passed on, to both runs" "$(sed -n 2p "$work/state/calls")" "test --no-fail-fast -p agency-node --locked -- --exact alpha::first beta::second"

# The summary.
summarize() { # summarize <report files...>; the summary goes to $work/summary, the rest to $output
  rm -f "$work/summary"
  output="$(GITHUB_STEP_SUMMARY="$work/summary" "$summary_script" "$@" 2>&1)"
}
printf 'rust: alpha::first\nweb: src/a.test.ts > suite > it\n' > "$work/one"
printf 'rust: alpha::first\ne2e: spec > title\n\n' > "$work/two"
summarize "$work/one" "$work/two" "$work/missing"
expect "each flaky test is listed once, by its runner" "$(grep -c '^- ' "$work/summary")" 3
# shellcheck disable=SC2016  # the backticks are for Markdown
case "$(cat "$work/summary")" in *'- `e2e: spec > title`'*'- `rust: alpha::first`'*'- `web: src/a.test.ts > suite > it`'*) ;; *) fail "the summary does not list them: $(cat "$work/summary")" ;; esac
expect "and each is a warning on the run" "$(printf '%s\n' "$output" | grep -c '^::warning title=Flaky test::')" 3
summarize "$work/missing"
case "$(cat "$work/summary")" in *"None: no test needed a retry."*) ;; *) fail "an empty run says nothing: $(cat "$work/summary")" ;; esac
expect "and gives no warning" "$(printf '%s' "$output" | grep -c '::warning')" 0
# With FLAKY_UPLOAD, the lines go to that file for the job's artifact, and the step says whether there were any.
rm -f "$work/out"
output="$(GITHUB_STEP_SUMMARY="$work/summary" GITHUB_OUTPUT="$work/out" FLAKY_UPLOAD="$work/upload/flaky.txt" "$summary_script" "$work/one" "$work/two" 2>&1)"
expect "the file to keep holds each flaky test once" "$(cat "$work/upload/flaky.txt")" "$(printf 'e2e: spec > title\nrust: alpha::first\nweb: src/a.test.ts > suite > it')"
expect "the step says there were some" "$(cat "$work/out")" "found=true"
rm -rf "$work/out" "$work/upload"
output="$(GITHUB_STEP_SUMMARY="$work/summary" GITHUB_OUTPUT="$work/out" FLAKY_UPLOAD="$work/upload/flaky.txt" "$summary_script" "$work/missing" 2>&1)"
[ ! -e "$work/upload/flaky.txt" ] || fail "a job with no flaky test keeps a file"
expect "the step says there were none" "$(cat "$work/out")" "found=false"

# The mutation run: report only, whatever it finds, unless it is asked to block. The base it reads the change against is set here (GITHUB_BASE_REF=main),
# not taken from the environment of whoever runs the tests: on a pull request that goes to another branch the runner exports that branch, and the
# synthetic repository below has only origin/main and origin/stacked.
mutants_script="$PWD/scripts/ci/mutants-in-diff.sh"
changed=(crates/agency-core/src/a.rs)
base_members='"crates/agency-core"'; tree_members='"crates/agency-core"'
base_members='"crates/agency-core"'; tree_members='"crates/agency-core"'
mutants() { # mutants <mode> [VAR=value...]: runs the script on a diff of one Rust line; sets status, output and $work/summary
  rm -rf "$work/state" "$work/mutants-run" "$work/summary"; mkdir -p "$work/state"
  FAKE_STATE="$work/state" FAKE_MODE="$1"; export FAKE_STATE FAKE_MODE
  shift
  # The change: one line added to each file of $changed. The checkout the run reads it from: a workspace whose members are $tree_members, on top of a
  # base (origin/main) whose members are $base_members, and in each file the one line the diff adds, with no function around it.
  : > "$work/changes.diff"; rm -rf "$work/tree"; mkdir -p "$work/tree"
  printf '[workspace]\nmembers = [%s]\n' "$base_members" > "$work/tree/Cargo.toml"
  git -C "$work/tree" init -q -b main
  git -C "$work/tree" add Cargo.toml
  git -C "$work/tree" -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m base
  git -C "$work/tree" update-ref refs/remotes/origin/main HEAD
  git -C "$work/tree" update-ref refs/remotes/origin/stacked HEAD
  printf '[workspace]\nmembers = [%s]\n' "$tree_members" > "$work/tree/Cargo.toml"
  for file in "${changed[@]}"; do
    printf -- 'diff --git a/%s b/%s\n--- a/%s\n+++ b/%s\n@@ -1 +1 @@\n-old\n+new\n' "$file" "$file" "$file" "$file" >> "$work/changes.diff"
    mkdir -p "$work/tree/$(dirname "$file")"; printf 'new\n' > "$work/tree/$file"
  done
  set +e
  output="$(cd "$work/tree" && env PATH="$fakes:$PATH" GITHUB_BASE_REF=main GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_DIFF="$work/changes.diff" MUTANTS_WORK="$work/mutants-run" "$@" "$mutants_script" 2>&1)"
  status=$?
  set -e
}
# The diff is made with rename detection whatever the checkout's configuration says: a file that moved adds none of the lines it keeps.
repo="$work/rename-repo"; rm -rf "$repo"; mkdir -p "$repo/src"
printf '[workspace]\nmembers = ["src"]\n' > "$repo/Cargo.toml"
printf 'fn a() {}\nfn b() {}\nfn c() {}\n' > "$repo/src/a.rs"
git -C "$repo" init -q -b main
git -C "$repo" config diff.renames false
git -C "$repo" add -A
git -C "$repo" -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m base
git -C "$repo" checkout -q -b change
git -C "$repo" mv src/a.rs src/b.rs
git -C "$repo" -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m move
rm -rf "$work/state" "$work/mutants-run" "$work/summary"; mkdir -p "$work/state"
(cd "$repo" && FAKE_STATE="$work/state" FAKE_MODE=caught FAKE_LIST_NONE=1 PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_WORK="$work/mutants-run" "$mutants_script" main > "$work/rename-output" 2>&1) || true
expect "a moved file is a rename in the diff of the run, whatever diff.renames says" "$(grep -c '^rename from src/a.rs$' "$work/mutants-run/changes.diff")" 1
expect "and the diff adds no line of it" "$(grep -c '^+fn ' "$work/mutants-run/changes.diff" || true)" 0
summary_has() { case "$(cat "$work/summary")" in *"$2"*) ;; *) fail "$1: the summary lacks '$2': $(cat "$work/summary")" ;; esac; }

mutants caught
expect "mutants that are all caught exit 0" "$status" 0
summary_has "all caught" "3 of 3 mutants judged (3 caught, 0 survived, 0 timed out, 0 did not compile)"
summary_has "all caught" "Every mutant that compiled was caught by a test."
expect "cargo mutants is asked for the listing of the diff, rust-items for the items of the changed file, and then cargo mutants is given the diff, the shard, the locked build and the output folder, and mutates in place" "$(cat "$work/state/calls")" "mutants --list --json --in-diff $work/mutants-run/judged.diff
run --quiet --locked --manifest-path $PWD/scripts/ci/rust-items/Cargo.toml -- crates/agency-core/src/a.rs
mutants --in-diff $work/mutants-run/judged.diff --no-shuffle --in-place --timeout 900 --cargo-arg=--locked --output $work/mutants-run --shard 0/1 --test-workspace=false"
case "$(cat "$work/summary")" in *"no mutant is made of"*) fail "a change that every line of is taken in names lines: $(cat "$work/summary")" ;; esac

# What each judged mutant cost is in the summary, the longest first, so that the shards can be sized from the runs.
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "all caught" '| `crates/agency-core/src/a.rs:1:1` | CaughtMutant | 10 |'
summary_has "all caught" "Time of each judged mutant"
mutants caught FAKE_BUILD_SECONDS=30 FAKE_TEST_SECONDS=600.9
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "a slow mutant" '| `crates/agency-core/src/a.rs:1:1` | CaughtMutant | 630 |'
mutants caught FAKE_SLOW_NAME=b.rs:3:1 FAKE_SLOW_SECONDS=100
expect "the longest mutant comes first in the table" "$(grep -n '^| `' "$work/summary" | sed -n 1p | grep -c 'b.rs:3:1')" 1
mutants caught FAKE_SLOW_NAME=a.rs:1:1 FAKE_SLOW_SECONDS=100
expect "and whichever it is" "$(grep -n '^| `' "$work/summary" | sed -n 1p | grep -c 'a.rs:1:1')" 1
# The base is the one the pull request goes to: a pull request stacked on another branch is read against origin/<that branch>.
mutants caught GITHUB_BASE_REF=stacked
expect "a base from GITHUB_BASE_REF other than main is read" "$status" 0
mutants caught GITHUB_BASE_REF=missing
expect "a base that is not there is an error, not main" "$status" 1

mutants slow MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM FAKE_BUILD_SECONDS=1 FAKE_TEST_SECONDS=1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "a stopped run still shows what it judged" '| `crates/agency-core/src/a.rs:1:1` | CaughtMutant | 2 |'
mutants nobase
case "$(cat "$work/summary")" in *"Time of each judged mutant"*) fail "a run that judged nothing shows a table: $(cat "$work/summary")" ;; esac

mutants missed MUTANTS_SHARD=2/4 MUTANTS_TEST_SECONDS=60
expect "a survivor is reported and the run still exits 0" "$status" 0
summary_has "missed" "4 of 4 mutants judged (1 caught, 1 survived, 1 timed out, 1 did not compile)"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "missed" '- `crates/agency-core/src/units.rs:121:5:replace_is_exceeded_with_true`'
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "missed" '- `crates/agency-core/src/b.rs:7:3:replace_g_with_false`'
summary_has "missed" "did not end in 60 seconds"
summary_has "missed" "shard 2/4"
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run with a survivor says every mutant was caught: $(cat "$work/summary")" ;; esac
# a caught mutant is not named as a survivor or a timeout: only the table of times (below them) has it
case "$(sed '/Time of each judged mutant/,$d' "$work/summary")" in *"replace_f_with_true"*) fail "a caught mutant is listed: $(cat "$work/summary")" ;; esac
expect "the shard and timeout are the ones asked for, first by the tests of the crate and then, for what they let through, by those of the workspace, each by its name and without the shard" "$(cat "$work/state/calls")" "$(printf 'mutants --in-diff %s/mutants-run/judged.diff --no-shuffle --in-place --timeout 60 --cargo-arg=--locked --output %s/mutants-run --shard 2/4 --test-workspace=false\nmutants --in-diff %s/mutants-run/judged.diff --no-shuffle --in-place --timeout 60 --cargo-arg=--locked --output %s/mutants-run --test-workspace=true --re ^crates/agency\\-core/src/units\\.rs:121:5:replace_is_exceeded_with_true$ --re ^crates/agency\\-core/src/b\\.rs:7:3:replace_g_with_false$' "$work" "$work" "$work" "$work")"

mutants missed MUTANTS_BLOCKING=1
expect "asked to block, a survivor fails the run" "$status" 1
mutants caught MUTANTS_BLOCKING=1
expect "asked to block, mutants that are all caught pass" "$status" 0

mutants hung
expect "a mutant that times out is not a survivor, and report only still exits 0" "$status" 0
mutants hung MUTANTS_BLOCKING=1
expect "asked to block, a timeout fails the run as a survivor does" "$status" 1

mutants broke
expect "a run that broke on an error of its own is red even when it only reports" "$status" 1
summary_has "broke" "cargo-mutants stopped on an error (exit 1), so this is not a complete answer."
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a broken run says every mutant was caught: $(cat "$work/summary")" ;; esac
mutants hung
case "$(cat "$work/summary")" in *"stopped on an error"*) fail "a timeout is called an error: $(cat "$work/summary")" ;; esac

mutants none
expect "a share with no mutant exits 0" "$status" 0
summary_has "none" "No mutant fell to this share."

# A Rust file in no member of the root workspace (desktop/ has a workspace of its own) is out of cargo-mutants' reach: this run judges nothing of it
# and does not name its lines as unjudged, whatever it is asked to block; the summary says which files it left. A file of the workspace in the
# same change is judged as before, and cargo-mutants is given the diff without the files it does not reach.
changed=(desktop/crates/desktop-words/src/lib.rs)
mutants caught FAKE_LIST_EMPTY=1 MUTANTS_BLOCKING=1
expect "a change of a desktop file only is not red, though no mutant is made of it" "$status" 0
summary_has "desktop only" "This pull request changes no Rust line of the root workspace."
summary_has "desktop only" "Not judged by this run"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "desktop only" '- `desktop/crates/desktop-words/src/lib.rs`'
case "$(cat "$work/summary")" in *"no mutant is made of"*) fail "a file outside the workspace is named as unjudged: $(cat "$work/summary")" ;; esac
expect "and nothing is listed, planned or mutated" "$(cat "$work/state/calls" 2>/dev/null || true)" ""
changed=(desktop/crates/desktop-words/src/lib.rs crates/agency-core/src/a.rs)
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "a change of both: the file of the workspace is still named as unjudged, and the run is red for it" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "both" '- `crates/agency-core/src/a.rs:1: new`'
case "$(sed '/Not judged by this run/,$d' "$work/summary")" in *"desktop/"*) fail "a file outside the workspace is named as unjudged: $(cat "$work/summary")" ;; esac
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "both" '- `desktop/crates/desktop-words/src/lib.rs`'
expect "cargo mutants is given the files of the workspace only" "$(grep -c 'desktop' "$work/mutants-run/judged.diff")" 0
expect "and rust-items is asked for them only" "$(grep -c 'rust-items.*desktop' "$work/state/calls")" 0
mutants caught
expect "a change of both, all caught, passes" "$status" 0
summary_has "both, caught" "3 of 3 mutants judged"
summary_has "both, caught" "Not judged by this run"
mutants none
summary_has "both, no mutant for the share" "No mutant fell to this share."
summary_has "both, no mutant for the share" "Not judged by this run"
# Added lines in code compiled for tests only are shown and are not red: no mutant can be made of them.
changed=(crates/agency-core/src/a.rs); base_members='"crates/agency-core"'; tree_members='"crates/agency-core"'
mutants caught FAKE_LIST_NONE=1 FAKE_ITEMS_TESTS=1 MUTANTS_BLOCKING=1
expect "an added line in code compiled for tests only is not red, whatever the listing says" "$status" 0
summary_has "test code" "Added lines in code compiled for tests only"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "test code" '- `crates/agency-core/src/a.rs:1`'
case "$(cat "$work/summary")" in *"no mutant is made of**"*) fail "test code is named as an added line no mutant is made of: $(cat "$work/summary")" ;; esac
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "the same line outside test code is red" "$status" 1
case "$(cat "$work/summary")" in *"compiled for tests only**"*) fail "a line outside test code is shown as test code: $(cat "$work/summary")" ;; esac
mutants none FAKE_ITEMS_TESTS=1 MUTANTS_BLOCKING=1
expect "a share with no mutant and only test code is not red" "$status" 0
summary_has "no mutant, test code" "No mutant fell to this share."
summary_has "no mutant, test code" "Added lines in code compiled for tests only"
mutants missed FAKE_ITEMS_TESTS=1 MUTANTS_BLOCKING=1
expect "a survivor is red beside test code" "$status" 1
summary_has "survivor beside test code" "Added lines in code compiled for tests only"
mutants caught FAKE_ITEMS_TESTS=1 MUTANTS_SHARD=1/2 MUTANTS_BLOCKING=1
case "$(cat "$work/summary")" in *"compiled for tests only"*) fail "a shard other than the first says what the first one reads: $(cat "$work/summary")" ;; esac
# The members are those of the base and of the checkout: a change that drops crates/agency-core from its own Cargo.toml still has its file judged
# (it is still a member for the base), and one that adds a member has that member's files judged.
changed=(crates/agency-core/src/a.rs); base_members='"crates/agency-core"'; tree_members='"crates/other"'
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "a member dropped from the manifest of the change is still judged: its unjudged line is named and the run is red" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "dropped member" '- `crates/agency-core/src/a.rs:1: new`'
expect "and is not listed as left out" "$(grep -c 'Not judged by this run' "$work/summary")" 0
changed=(crates/agency-core/src/a.rs); base_members='"crates/other"'; tree_members='"crates/agency-core"'
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "a member that the change adds to the manifest is judged too" "$status" 1
changed=(crates/agency-core/src/a.rs); base_members='"crates/other"'; tree_members='"crates/other"'
mutants caught FAKE_LIST_EMPTY=1 MUTANTS_BLOCKING=1
expect "a file that neither manifest holds is left out, however blocking" "$status" 0
summary_has "neither" "Not judged by this run"
base_members='"crates/agency-core"'; tree_members='"crates/agency-core"'
changed=(crates/agency-core/src/a.rs)
mutants caught MUTANTS_BLOCKING=1
expect "a change inside the workspace names no file as not judged" "$(grep -c 'Not judged by this run' "$work/summary")" 0
# An answer about the workspace that cannot be read is an error, never "everything is in it".
changed=(crates/agency-core/src/a.rs)
mutants caught
rm -rf "$work/state" "$work/mutants-run" "$work/summary"; mkdir -p "$work/state"; rm -f "$work/tree/Cargo.toml"
set +e; output="$(cd "$work/tree" && FAKE_STATE="$work/state" FAKE_MODE=caught PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_DIFF="$work/changes.diff" MUTANTS_WORK="$work/mutants-run" "$mutants_script" 2>&1)"; status=$?; set -e
expect "a root whose Cargo.toml cannot be read fails the run" "$status" 1
rm -rf "$work/state" "$work/mutants-run" "$work/summary"; mkdir -p "$work/state"; printf '[workspace]\nmembers = ["crates/agency-core"]\n' > "$work/tree/Cargo.toml"
git -C "$work/tree" update-ref -d refs/remotes/origin/main
set +e; output="$(cd "$work/tree" && FAKE_STATE="$work/state" FAKE_MODE=caught PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_DIFF="$work/changes.diff" MUTANTS_WORK="$work/mutants-run" "$mutants_script" 2>&1)"; status=$?; set -e
expect "a base whose Cargo.toml cannot be read fails the run, and the checkout's is not used instead" "$status" 1
summary_has "no base" "members of the workspace could not be read"
summary_has "no Cargo.toml" "members of the workspace could not be read"
expect "and nothing is mutated" "$(cat "$work/state/calls" 2>/dev/null || true)" ""

# The diff the run builds from git is made without quoting a non-ASCII file name, which mutants_unjudged.py reads.
repo="$work/quote-repo"; rm -rf "$repo"; mkdir -p "$repo/src"
printf '[workspace]\nmembers = ["src"]\n' > "$repo/Cargo.toml"
git -C "$repo" init -q -b main
git -C "$repo" add Cargo.toml
git -C "$repo" -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m base
git -C "$repo" checkout -q -b change
printf 'fn a() {}\n' > "$repo/src/$(printf '\303\251').rs"
git -C "$repo" add -A
git -C "$repo" -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q -m change
rm -rf "$work/state" "$work/mutants-run" "$work/summary"; mkdir -p "$work/state"
(cd "$repo" && FAKE_STATE="$work/state" FAKE_MODE=caught FAKE_LIST_NONE=1 PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_WORK="$work/mutants-run" MUTANTS_BLOCKING=1 "$mutants_script" main > "$work/quote-output" 2>&1) && quote_status=0 || quote_status=$?
expect "a change to a file with a non-ASCII name is read, and its line named" "$quote_status" 1
case "$(cat "$work/summary")" in *"src/é.rs:1: fn a() {}"*) ;; *) fail "the non-ASCII file is not named: $(cat "$work/summary" "$work/quote-output")" ;; esac

# The added lines that no mutant is made of: only the first share asks, before it mutates anything, and it is red only when asked to block.
mutants caught FAKE_LIST_NONE=1
expect "report only, a line no mutant is made of is named and the run exits 0" "$status" 0
summary_has "unjudged" "Added lines no mutant is made of"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "unjudged" '- `crates/agency-core/src/a.rs:1: new`'
summary_has "unjudged" "3 of 3 mutants judged"
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "asked to block, a run that judged everything it had but left a line unjudged fails" "$status" 1
summary_has "unjudged, blocking" "Every mutant that compiled was caught by a test."
summary_has "unjudged, blocking" "red for the added lines below, not for a mutant"
mutants caught FAKE_LIST_NONE=1
case "$(cat "$work/summary")" in *"red for the added lines below"*) fail "a run that only reports says it is red: $(cat "$work/summary")" ;; esac
# The case of agency#2907: the first pass missed two mutants, the re-run caught them, and a line no mutant is made of is what turns the share red.
mutants missed FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1 FAKE_MODE_WORKSPACE=rescued
expect "a miss caught on the re-run, and a line no mutant is made of: red, and the summary says it is for the line" "$status" 1
summary_has "caught on the re-run, unjudged line" "Every mutant that compiled was caught by a test."
summary_has "caught on the re-run, unjudged line" "red for the added lines below, not for a mutant"
mutants missed MUTANTS_BLOCKING=1 FAKE_MODE_WORKSPACE=rescued
expect "a miss caught on the re-run and no line unjudged: exit 0" "$status" 0
case "$(cat "$work/summary")" in *"red for the added lines below"*) fail "a green run says it is red for lines: $(cat "$work/summary")" ;; esac
mutants caught FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1 MUTANTS_SHARD=1/4
expect "another share than the first does not ask, and is not red for it" "$status" 0
case "$(cat "$work/state/calls")" in *"--list"* | *"rust-items"*) fail "a share that is not the first asks for the listing or the items: $(cat "$work/state/calls")" ;; esac
mutants none FAKE_LIST_NONE=1
summary_has "no mutant at all" "No mutant fell to this share."
summary_has "no mutant at all" "Added lines no mutant is made of"
expect "a change that every mutant was skipped of is named, report only" "$status" 0
mutants none FAKE_LIST_NONE=1 MUTANTS_BLOCKING=1
expect "and it is red when asked to block, though the share had nothing to judge" "$status" 1
mutants none MUTANTS_BLOCKING=1
expect "a share with nothing to judge and nothing unjudged is not red" "$status" 0
mutants caught FAKE_LIST_FAILS=1
expect "a listing that fails fails the run, so that nobody reads it as none" "$status" 1
summary_has "listing fails" "could not list the mutants"
expect "and nothing is mutated" "$(grep -c -- '--in-place' "$work/state/calls")" 0
mutants caught FAKE_LIST_JUNK=1
expect "a listing that cannot be read fails the run" "$status" 1
summary_has "junk listing" "could not be read"
mutants caught FAKE_LIST_EMPTY=1
expect "an empty listing is the answer 'no mutant' and not an error: the line is named, report only" "$status" 0
summary_has "empty listing" "Added lines no mutant is made of"
mutants caught FAKE_LIST_EMPTY=1 MUTANTS_BLOCKING=1
expect "and it is red when asked to block" "$status" 1
mutants caught FAKE_ITEMS_FAILS=1
expect "items that cannot be read fail the run, so that nobody reads them as none" "$status" 1
summary_has "items fail" "rust-items could not read the changed sources"
expect "and nothing is mutated either" "$(grep -c -- '--in-place' "$work/state/calls")" 0
mutants caught FAKE_ITEMS_JUNK=1
expect "items that are not JSON fail the run" "$status" 1
summary_has "junk items" "could not be read"

mutants nobase
expect "a baseline that fails judges nothing and fails the run, so that it is seen" "$status" 1
summary_has "no baseline" "No mutant was judged (cargo-mutants exit 4)."

mutants slow MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM
expect "a run that reaches its time limit still reports what it judged and exits 0" "$status" 0
summary_has "time limit" "1 of 3 mutants judged"
summary_has "time limit" "the run was stopped after 0.02 minutes"
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run stopped by its limit says every mutant was caught: $(cat "$work/summary")" ;; esac
summary_has "time limit" "Not judged in time: 2 of 3 mutants"
case "$output" in *"::warning title=Mutants not judged in time::2 of 3 mutants of shard 0/1 were not judged in 0.02 minutes"*) ;; *) fail "the check has no warning that counts what was left: $output" ;; esac
mutants slow MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "asked to block, a run that reached its limit with no survivor is not red: it says how many it left" "$status" 0
summary_has "time limit, blocking" "Not judged in time: 2 of 3 mutants"
case "$output" in *"::warning title=Mutants not judged in time::2 of 3 mutants"*) ;; *) fail "blocking, the check has no warning that counts what was left: $output" ;; esac
mutants caught MUTANTS_BLOCKING=1
case "$output" in *"::warning"*) fail "a run that judged everything warns of mutants not judged: $output" ;; esac
case "$(cat "$work/summary")" in *"Not judged in time"*) fail "a run that judged everything says it did not: $(cat "$work/summary")" ;; esac
mutants short MUTANTS_BLOCKING=1
expect "a run that ended by itself with mutants left unjudged is red: only the time limit excuses that" "$status" 1
mutants slowmiss MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "a mutant the crate's tests let through, with no time left to judge it by the workspace's, is red when the run blocks" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "no time left for the second pass" '- `crates/agency-core/src/a.rs:1:1:replace_f_with_true`'
summary_has "no time left for the second pass" "**Not confirmed**"
summary_has "no time left for the second pass" "1 not confirmed"
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run with a mutant not confirmed says every mutant was caught: $(cat "$work/summary")" ;; esac
case "$(sed '/\*\*Not confirmed/,$d' "$work/summary")" in *"replace_f_with_true"*) fail "a mutant not confirmed is listed as a survivor: $(cat "$work/summary")" ;; esac
mutants slowmiss MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM
expect "a run that only reports is not red for a mutant it did not confirm" "$status" 0
# The second pass is of the whole workspace: it catches what the crate's tests let through, or it does not.
mutants missed MUTANTS_BLOCKING=1 FAKE_MODE_WORKSPACE=rescued
expect "mutants the crate's tests let through and the workspace's tests catch are not survivors" "$status" 0
summary_has "rescued" "4 of 4 mutants judged (3 caught, 0 survived, 0 timed out, 1 did not compile)"
summary_has "rescued" "Every mutant that compiled was caught by a test."
mutants missed MUTANTS_BLOCKING=1 FAKE_MODE_WORKSPACE=missed
expect "a mutant the workspace's tests let through too is a survivor" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "survivor of both" '- `crates/agency-core/src/units.rs:121:5:replace_is_exceeded_with_true`'
mutants caught MUTANTS_BLOCKING=1
expect "nothing is judged a second time when the crate's tests caught every mutant" "$(cat "$work/state/calls" | grep -c -- '--test-workspace=true')" 0
mutants missed MUTANTS_BLOCKING=1 FAKE_MODE_WORKSPACE=slowmiss MUTANTS_MINUTES=0.05 MUTANTS_SECOND_PASS_SECONDS=1 MUTANTS_STOP_SIGNAL=TERM
expect "a second pass stopped at the limit leaves what it did not reach unconfirmed, and that is red when the run blocks" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "second pass stopped" '- `crates/agency-core/src/units.rs:121:5:replace_is_exceeded_with_true`'
summary_has "second pass stopped" "**Not confirmed**"
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run with mutants not confirmed says every mutant was caught: $(cat "$work/summary")" ;; esac
mutants noname
expect "a survivor whose name cannot be read for the second pass is an error, never a clean answer" "$status" 1
summary_has "no name" "cargo-mutants stopped on an error (exit 70), so this is not a complete answer."
# The first pass stops early enough that the second has the time that is kept for it.
mutants slowmiss MUTANTS_MINUTES=0.1 MUTANTS_SECOND_PASS_MINUTES=0.05 MUTANTS_SECOND_PASS_SECONDS=1 MUTANTS_STOP_SIGNAL=TERM FAKE_MODE_WORKSPACE=rescuedslow
expect "the first pass is stopped before the limit, so that the second pass runs" "$(grep -c -- '--test-workspace=true' "$work/state/calls")" 1
mutants brokemiss MUTANTS_BLOCKING=1
expect "an error of the first pass is red" "$status" 1
expect "and the tests of the workspace do not run after it" "$(grep -c -- '--test-workspace=true' "$work/state/calls")" 0
mutants hung MUTANTS_BLOCKING=1
expect "a mutant that timed out in the crate's tests is judged again by the workspace's" "$(grep -c -- '--test-workspace=true' "$work/state/calls")" 1
# A run with only a survivor, or only a timeout, left after the second pass does not say that every mutant was caught.
mutants missonly FAKE_MODE_WORKSPACE=missonly
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run whose only open mutant is a survivor says every mutant was caught: $(cat "$work/summary")" ;; esac
mutants hung
case "$(cat "$work/summary")" in *"Every mutant"*) fail "a run whose only open mutant is a timeout says every mutant was caught: $(cat "$work/summary")" ;; esac
mutants missed FAKE_MODE_WORKSPACE=broke
expect "an error of the second pass is red even when the run only reports" "$status" 1
summary_has "second pass broke" "cargo-mutants stopped on an error (exit 1), so this is not a complete answer."
mutants caught
case "$output" in *"Room to build in (at the start)"*"/tmp:"*"Room to build in (at the end)"*"/tmp:"*) ;; *) fail "the log of a run does not say how much room there was at the start and at the end: $output" ;; esac
mutants nodiskmiss MUTANTS_BLOCKING=1
expect "a first pass that ran out of disk is red" "$status" 1
summary_has "out of disk, first pass" "**Out of disk:**"
case "$(cat "$work/summary")" in *"Survivors"* | *"units.rs"*) fail "a run that ran out of disk names survivors: $(cat "$work/summary")" ;; esac
expect "and the tests of the workspace do not run after it" "$(grep -c -- '--test-workspace=true' "$work/state/calls")" 0
mutants missed FAKE_MODE_WORKSPACE=nodisk
expect "a second pass that ran out of disk is red even when the run only reports" "$status" 1
summary_has "out of disk, second pass" "**Out of disk:**"
summary_has "out of disk, the place" "Filesystem"
summary_has "out of disk, the places it writes to" "/tmp:"
case "$(cat "$work/summary")" in *"Survivors"* | *"units.rs"* | *"stopped on an error"*) fail "a second pass that ran out of disk is told as survivors or as an error of cargo-mutants: $(cat "$work/summary")" ;; esac
mutants missed FAKE_MODE_WORKSPACE=junkout
expect "outcomes of the second pass that cannot be read are an error" "$status" 1
summary_has "second pass junk" "cargo-mutants stopped on an error (exit 70), so this is not a complete answer."
# The first pass reached the limit; what it left is not judged, though the second pass judges its survivor.
mutants slowmiss MUTANTS_MINUTES=1 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1 MUTANTS_SECOND_PASS_SECONDS=0 FAKE_MODE_WORKSPACE=rescuedslow
expect "a run stopped at its limit is not red for the mutants it left, though its survivor is caught by the workspace's tests" "$status" 0
summary_has "stopped, then second pass" "Not judged in time: 2 of 3 mutants"
mutants slow MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1 FAKE_LIST_NONE=1
expect "a line no mutant is made of is red though the run was stopped at its limit" "$status" 1
mutants slowlisted MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "a run stopped before it judged one, its mutants listed, is not red either" "$status" 0
summary_has "stopped before the first" "Not judged in time: 3 of 3 mutants"
summary_has "stopped before the first" "before it judged one"
case "$output" in *"::warning title=Mutants not judged in time::3 of 3 mutants of shard 0/1"*) ;; *) fail "no warning for a run stopped before the first mutant: $output" ;; esac
mutants slownothing MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "a run stopped before it listed anything is not red, and says that it knows no count" "$status" 0
summary_has "stopped before listing" "Not judged in time: all the mutants of the share"
case "$output" in *"::warning title=Mutants not judged in time::none of the mutants of shard 0/1 was judged in 0.02 minutes"*) ;; *) fail "no warning for a run stopped before it listed: $output" ;; esac
mutants slowlisted MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1 FAKE_LIST_NONE=1
expect "a run stopped before the first mutant is red for a line no mutant is made of" "$status" 1

# The Rust coreutils' timeout (ubuntu-26.04) ends 137 after the limit where GNU's ends 124: the limit is still the limit.
mkdir -p "$work/rust-timeout"
real_timeout="$fakes/timeout"
printf '#!/usr/bin/env bash\n"%s" "$@"\nexit 137\n' "$real_timeout" > "$work/rust-timeout/timeout"
chmod +x "$work/rust-timeout/timeout"
mutants slow PATH="$work/rust-timeout:$fakes:$PATH" MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM
expect "a limit that the timeout reports as 137 is still the limit, and report only exits 0" "$status" 0
summary_has "137 after the limit" "the run was stopped after 0.02 minutes"
mutants slow PATH="$work/rust-timeout:$fakes:$PATH" MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "asked to block, it is not red as a stopped run is not" "$status" 0
summary_has "137 after the limit, blocking" "Not judged in time: 2 of 3 mutants"
# An error that cargo-mutants writes after the limit is an error: the Rust timeout passes its status on (1), and it is not the limit.
mkdir -p "$work/rust-timeout-error"
printf '#!/usr/bin/env bash\n"%s" "$@"\nexit 1\n' "$real_timeout" > "$work/rust-timeout-error/timeout"
chmod +x "$work/rust-timeout-error/timeout"
mutants slow PATH="$work/rust-timeout-error:$fakes:$PATH" MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM
expect "an error status after the limit is red even when the run only reports" "$status" 1
summary_has "error after the limit" "stopped on an error (exit 1)"
case "$(cat "$work/summary")" in *"Not judged in time"*) fail "an error after the limit is read as not judged in time: $(cat "$work/summary")" ;; esac
case "$output" in *"::warning"*) fail "an error after the limit has the warning of a run that was only slow: $output" ;; esac
mutants slow PATH="$work/rust-timeout-error:$fakes:$PATH" MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM MUTANTS_BLOCKING=1
expect "and so when it blocks" "$status" 1
mutants slowlisted PATH="$work/rust-timeout-error:$fakes:$PATH" MUTANTS_MINUTES=0.02 MUTANTS_STOP_SIGNAL=TERM
expect "an error after the limit before any mutant was judged is red too" "$status" 1
mutants caught PATH="$work/rust-timeout:$fakes:$PATH" MUTANTS_MINUTES=10
expect "a 137 well before the limit is an error, not the limit" "$status" 1
summary_has "early 137" "stopped on an error (exit 137)"

: > "$work/changes.diff"
rm -rf "$work/state" "$work/summary"; mkdir -p "$work/state"
FAKE_STATE="$work/state" FAKE_MODE=caught; export FAKE_STATE FAKE_MODE
PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_DIFF="$work/changes.diff" MUTANTS_WORK="$work/mutants-run" "$mutants_script" > /dev/null
summary_has "no Rust line" "changes no Rust line"
expect "and cargo mutants does not run" "$(cat "$work/state/calls" 2>/dev/null || true)" ""

# How many shards a change needs: the mutants it has, two to a shard, at most twelve shards.
# A workspace of its own below the top of the repository (crates/agency-client-protocol), judged by a run of its own: cargo-mutants runs in that directory
# with the diff of its files written relative to it, the summary names the files from the top, and what lies outside it is left to the root run.
workspace=crates/agency-client-protocol
changed=("$workspace/src/keys.rs")
base_members='"crates/agency-core"'; tree_members='"crates/agency-core"'
mutants caught MUTANTS_ROOT="$workspace" FAKE_LIST_FILE=src/keys.rs FAKE_MUTANT_DIR=src MUTANTS_BLOCKING=1
expect "a run of a workspace below the top, all caught, passes" "$status" 0
summary_has "workspace" "Mutation testing of the Rust lines changed in $workspace (shard 0/1, report only)"
summary_has "workspace" "3 of 3 mutants judged"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "workspace" '| `crates/agency-client-protocol/src/a.rs:1:1` | CaughtMutant | 10 |'
case "$(cat "$work/summary")" in *"no mutant is made of"*) fail "the listing of the workspace does not take in the line of the top-level path: $(cat "$work/summary")" ;; esac
expect "the diff cargo-mutants is given is written relative to the workspace" "$(grep -c '^+++ b/src/keys.rs$' "$work/mutants-run/judged-relative.diff")" 1
expect "and has no path from the top" "$(grep -c "$workspace" "$work/mutants-run/judged-relative.diff")" 0
expect "cargo mutants lists and mutates with that diff, rust-items reads the files by their paths from the top" "$(cat "$work/state/calls")" "mutants --list --json --in-diff $work/mutants-run/judged-relative.diff
run --quiet --locked --manifest-path $PWD/scripts/ci/rust-items/Cargo.toml -- $workspace/src/keys.rs
mutants --in-diff $work/mutants-run/judged-relative.diff --no-shuffle --in-place --timeout 900 --cargo-arg=--locked --output $work/mutants-run --shard 0/1"
expect "cargo mutants runs in the workspace and rust-items at the top" "$(sed "s#$work/tree#TOP#" "$work/state/dirs" | tr '\n' ' ')" "TOP/$workspace TOP TOP/$workspace "
mutants caught MUTANTS_ROOT="$workspace" FAKE_LIST_NONE=1 FAKE_MUTANT_DIR=src MUTANTS_BLOCKING=1
expect "a line of the workspace that no mutant is made of is named by its path from the top, and the blocking run is red" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "workspace unjudged" "- \`$workspace/src/keys.rs:1: new\`"
changed=("$workspace/src/keys.rs")
mutants missed MUTANTS_ROOT="$workspace" FAKE_LIST_FILE=src/keys.rs FAKE_MUTANT_DIR=src MUTANTS_BLOCKING=1
expect "a survivor of a workspace is red, whatever the root" "$status" 1
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "workspace survivor" "- \`$workspace/src/units.rs:121:5:replace_is_exceeded_with_true\`"
# shellcheck disable=SC2016  # the backticks are for Markdown
summary_has "workspace timeout" "- \`$workspace/src/b.rs:7:3:replace_g_with_false\`"
changed=("$workspace/src/keys.rs" crates/agency-core/src/a.rs desktop/crates/desktop-words/src/lib.rs)
mutants caught MUTANTS_ROOT="$workspace" FAKE_LIST_FILE=src/keys.rs FAKE_MUTANT_DIR=src MUTANTS_BLOCKING=1
expect "the files of other workspaces are not this run's: not given to cargo-mutants and not named" "$(grep -c 'agency-core\|desktop' "$work/mutants-run/judged-relative.diff" "$work/mutants-run/judged.diff" | tr '\n' ' ')" "$work/mutants-run/judged-relative.diff:0 $work/mutants-run/judged.diff:0 "
case "$(cat "$work/summary")" in *"Not judged by this run"*) fail "a run of a workspace names the files of the root as not judged: $(cat "$work/summary")" ;; esac
changed=(crates/agency-core/src/a.rs)
mutants caught MUTANTS_ROOT="$workspace" MUTANTS_BLOCKING=1
expect "a change with no file below the workspace is not red" "$status" 0
summary_has "nothing below" "This pull request changes no Rust line of $workspace."
expect "and nothing is listed, planned or mutated" "$(cat "$work/state/calls" 2>/dev/null || true)" ""
changed=("$workspace/src/keys.rs")
mutants caught MUTANTS_ROOT="$workspace/" 
expect "a root written with a slash at its end is refused, since it cannot be told from a file" "$status" 1
mutants caught MUTANTS_ROOT=..
expect "a root that leaves the repository is refused" "$status" 1
changed=(crates/agency-core/src/a.rs)
mutants caught
expect "a run with no root is the root workspace's, as before" "$(sed "s#$work/tree#TOP#" "$work/state/dirs" | sort -u | tr '\n' ' ')" "TOP "
mutants caught FAKE_LIST_EMPTY=1
case "$(cat "$work/summary")" in *"in crates/"*) fail "the root run is named after a workspace: $(cat "$work/summary")" ;; esac

shards_script="$PWD/scripts/ci/mutants-shards.sh"
shards() { # shards <planned> [VAR=value...]: sets status, output (shards=, planned=, left=) and $work/summary
  rm -rf "$work/state" "$work/summary"; mkdir -p "$work/state"
  FAKE_STATE="$work/state" FAKE_MODE=caught FAKE_PLANNED="$1"; export FAKE_STATE FAKE_MODE FAKE_PLANNED
  shift
  printf -- '--- a/crates/agency-core/src/a.rs\n+++ b/crates/agency-core/src/a.rs\n@@ -1 +1 @@\n-old\n+new\n' > "$work/changes.diff"
  set +e
  output="$(env PATH="$fakes:$PATH" GITHUB_STEP_SUMMARY="$work/summary" MUTANTS_DIFF="$work/changes.diff" "$@" "$shards_script" 2>&1)"
  status=$?
  set -e
}
answer() { printf '%s\n' "$output" | sed -n "s/^$1=//p"; }
shards 0
expect "a change with no mutant is one empty share" "$(answer shards) $(answer planned) $(answer left)" '["0/1"] 0 0'
shards 1
expect "one mutant is one shard" "$(answer shards)" '["0/1"]'
shards 2
expect "two mutants fit the one shard" "$(answer shards)" '["0/1"]'
shards 3
expect "three mutants take two shards" "$(answer shards) $(answer planned)" '["0/2","1/2"] 3'
shards 5
expect "five mutants take three shards" "$(answer shards)" '["0/3","1/3","2/3"]'
shards 24
expect "twenty-four mutants fill twelve shards, none left" "$(printf '%s' "$(answer shards)" | grep -o '"' | wc -l) $(answer left)" "24 0"
shards 25
expect "one more is left, not given a thirteenth shard" "$(printf '%s' "$(answer shards)" | grep -o '"' | wc -l) $(answer left)" "24 1"
shards 128
expect "a change of 128 mutants is judged in twelve shards and says how many fit none" "$(answer left)" "104"
summary_has "too large" "104 mutants fit no shard"
shards 5
case "$(cat "$work/summary")" in *"fit no shard"*) fail "a change that fits says it does not: $(cat "$work/summary")" ;; esac
summary_has "the count" "5 mutants, in 3 shards of up to 2 (at most 12 shards)"
shards 10 MUTANTS_PER_SHARD=5 MUTANTS_MAX_SHARDS=3
expect "the share and the most shards are the ones asked for" "$(answer shards) $(answer left)" '["0/2","1/2"] 0'
shards 40 MUTANTS_PER_SHARD=5 MUTANTS_MAX_SHARDS=3
expect "and what they cannot take is left" "$(answer left)" "25"
expect "cargo mutants is asked to list the mutants of the diff" "$(cat "$work/state/calls")" "mutants --list --in-diff $work/changes.diff"
shards 3 FAKE_LIST_BLANKS=1
expect "blank lines of the list are not mutants" "$(answer planned) $(answer shards)" '3 ["0/2","1/2"]'
shards 3 FAKE_LIST_FAILS=1
expect "a list that cannot be read fails the run, it is not guessed" "$status" 1
case "$output" in *'shards='*) fail "a failed list still prints shards: $output" ;; esac
shards 3 MUTANTS_PER_SHARD=0
expect "no mutant to a shard is refused" "$status" 2
shards 3 MUTANTS_MAX_SHARDS=x
expect "a share that is not a number is refused" "$status" 2
shards 3 MUTANTS_PER_SHARD= MUTANTS_MAX_SHARDS=
expect "a share left empty (an input a workflow does not set) is the default" "$status $(answer shards)" '0 ["0/2","1/2"]'
: > "$work/changes.diff"
rm -rf "$work/state"; mkdir -p "$work/state"
output="$(FAKE_STATE="$work/state" PATH="$fakes:$PATH" MUTANTS_DIFF="$work/changes.diff" "$shards_script" 2>&1)"
expect "a change with no Rust line is one empty share" "$(answer shards) $(answer planned)" '["0/1"] 0'
expect "and cargo mutants does not run" "$(cat "$work/state/calls" 2>/dev/null || true)" ""

[ "$failures" -eq 0 ] && echo "ci-scripts: ok"
exit "$failures"
