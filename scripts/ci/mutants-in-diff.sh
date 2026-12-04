#!/usr/bin/env bash
# Mutation testing of the Rust lines a pull request changes: cargo-mutants puts each deciding line wrong, one at a time, and runs the tests,
# which must fail. A mutant they let through is a survivor, and the summary of the run names it (file, line, the change made).
#
# Report only: it exits 0 whatever it finds, unless MUTANTS_BLOCKING=1, which exits 1 when a mutant survived or timed out, or when an added line
# outside the test files is one that no mutant is made of (the first share, 0/n, asks cargo-mutants and reads its answer with mutants_unjudged.py, and rust-items for the
# items inside a function body: a function under `mutants::skip`, however spelled, is judged by nothing, and a green run says nothing of it).
# A run that reaches its time limit with no survivor is not red for it: a mutant takes 5 to 19 minutes on a hosted runner, and a share that runs out
# of time has said nothing wrong about the change. It ends green and says "Not judged in time: N of M mutants", in its summary and as a warning on
# the check (the title is NOT_JUDGED_TITLE of scripts/ci/machine_ready.py, which reads it: such a leg is not taken for a judged one).
# A Rust file in no member of the root Cargo workspace (desktop/ is a workspace of its own) is not judged and not named as unjudged: the run leaves
# it out and the summary says so. A workspace of its own that has a run of its own (MUTANTS_ROOT) is judged there.
#   usage: scripts/ci/mutants-in-diff.sh [base]      base is what the pull request goes to (default: origin/$GITHUB_BASE_REF, else origin/main)
#   MUTANTS_SHARD    k/n, k from 0: the share of the mutants this run takes, so that several runs split a large change (default 0/1)
#   MUTANTS_MINUTES  the run stops after this long, and the summary says how many mutants it left (default 20)
#   MUTANTS_TEST_SECONDS  how long the tests of one mutant may take before it counts as a timeout (default 900)
#   MUTANTS_STOP_SIGNAL  what stops the run at its time limit (default INT, which cargo-mutants answers by writing what it has judged)
#   MUTANTS_DIFF     a diff to read instead of the pull request's own
#   MUTANTS_WORK     where the run writes (default target/mutants-run)
#   MUTANTS_ROOT     the workspace to mutate when it is one of its own below the top of the repository, such as crates/agency-client-protocol (default .,
#                    the root workspace). The run judges the files below it and nothing else: cargo-mutants runs in that directory, with the diff of those
#                    files written relative to it (mutants_unjudged.py --relative), and the summary names every file by its path from the top.
set -euo pipefail

base="${1:-origin/${GITHUB_BASE_REF:-main}}"
shard="${MUTANTS_SHARD:-0/1}"
work="${MUTANTS_WORK:-target/mutants-run}"
root="${MUTANTS_ROOT:-.}"
in_root=""
shown=""
if [ "${root}" != . ]; then in_root=" in ${root}"; shown="${root}/"; fi
title="### Mutation testing of the Rust lines changed${in_root} (shard ${shard}, report only)"
mkdir -p "${work}"
# The run changes directory to the workspace it mutates, so the places it reads and writes are absolute.
work="$(cd "${work}" && pwd)"
here="$(cd "$(dirname "$0")" && pwd)"

say() {
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then tee -a "${GITHUB_STEP_SUMMARY}"; else cat; fi
}

diff_file="${MUTANTS_DIFF:-${work}/changes.diff}"
if [ -z "${MUTANTS_DIFF:-}" ]; then
  # core.quotePath=false: a file name with a non-ASCII character is written as it is, which mutants_unjudged.py reads.
  git -c core.quotePath=false diff --no-color "${base}...HEAD" -- '*.rs' > "${diff_file}"
fi
if [ ! -s "${diff_file}" ]; then
  printf '%s\n\nThis pull request changes no Rust line.\n' "${title}" | say
  exit 0
fi

# A Rust file in no member of the root workspace (desktop/ is a workspace of its own) is out of reach of this cargo-mutants: it makes no mutant of
# it, so the run judges nothing of it and the unjudged check below has nothing to say of it. The summary names those files, and what is left of
# the diff is what everything below works on. Which files are in the workspace is read from ./Cargo.toml and from the Cargo.toml of the base: a pull
# request that drops a member from its own manifest does not take that member's files out of the run. An answer that cannot be read is an error.
cannot_split() { printf '%s\n\n%s\n' "${title}" 'The members of the workspace could not be read (mutants_unjudged.py, and Cargo.toml at the base), so which changed files this run judges is not known.' | say; exit 1; }
outside_note=""
mutate_diff="${work}/judged.diff"
if [ "${root}" = . ]; then
  base_manifest="${work}/base-Cargo.toml"
  git show "${base}:Cargo.toml" > "${base_manifest}" || cannot_split
  python3 -I -B "${here}/mutants_unjudged.py" --outside . "${diff_file}" "${base_manifest}" > "${work}/outside-workspace.txt" || cannot_split
  python3 -I -B "${here}/mutants_unjudged.py" --inside . "${diff_file}" "${base_manifest}" > "${work}/judged.diff" || cannot_split
  if [ -s "${work}/outside-workspace.txt" ]; then
    # shellcheck disable=SC2016  # the backticks are for Markdown
    outside_note="$(printf '**Not judged by this run**: Rust files outside the root Cargo workspace, which this cargo-mutants does not reach (a workspace of its own is judged by a run of its own where the workflow has one, MUTANTS_ROOT). A reviewer reads them.\n\n%s\n' "$(sed 's/^/- `/; s/$/`/' "${work}/outside-workspace.txt")")"
  fi
  judged_of="the root workspace"
else
  # A workspace of its own: its files, once as cargo-mutants in that directory reads them and once with their paths from the top, which the check of
  # the added lines (the test files are told by those paths) and the summary use. A name that is not a directory below the top is an error.
  bad_root() { printf '%s\n\n%s\n' "${title}" "MUTANTS_ROOT=${root} is not the name of a directory below the top of the repository." | say; exit 1; }
  python3 -I -B "${here}/mutants_unjudged.py" --relative "${root}" "${diff_file}" > "${work}/judged-relative.diff" || bad_root
  python3 -I -B "${here}/mutants_unjudged.py" --below "${root}" "${diff_file}" > "${work}/judged.diff" || bad_root
  mutate_diff="${work}/judged-relative.diff"
  judged_of="${root}"
fi
if [ ! -s "${work}/judged.diff" ]; then
  { printf '%s\n\nThis pull request changes no Rust line of %s.\n' "${title}" "${judged_of}"; [ -z "${outside_note}" ] || printf '\n%s\n' "${outside_note}"; } | say
  exit 0
fi
diff_file="${work}/judged.diff"

# The added lines that no mutant is made of, found by one share only: the answer is the same for every share, and one red leg is enough for
# the machine (every leg must be green) and for a reviewer. It is asked before the run, which mutates the checkout. An answer that cannot be
# read is an error, never "none".
unjudged=""
test_code=""
if [ "${shard%%/*}" = 0 ]; then
  stop_unjudged() { printf '%s\n\n%s\n' "${title}" "$1" | say; exit 1; }
  listed="${work}/mutants-listed.json"
  (cd "${root}" && cargo mutants --list --json --in-diff "${mutate_diff}") > "${listed}" \
    || stop_unjudged 'cargo-mutants could not list the mutants of the change, so what it makes none of is not known.'
  # A change none of whose lines has a mutant (only files outside the workspace, say) is answered with nothing at all, not with `[]`.
  [ -s "${listed}" ] || echo '[]' > "${listed}"
  if [ "${root}" != . ]; then
    # It names the files as the workspace it ran in does; the diff the check reads has them from the top.
    jq --arg shown "${shown}" 'map(.file |= $shown + .)' "${listed}" > "${listed}.top" \
      || stop_unjudged 'The list of the mutants could not be read (it is not a list of mutants).'
    mv "${listed}.top" "${listed}"
  fi
  # The items written inside a function body, from the parser cargo-mutants reads the source with: a body's mutant spans them all.
  python3 -I -B "${here}/mutants_unjudged.py" --files "${diff_file}" > "${work}/rust-files.txt" \
    || stop_unjudged 'The files of the change could not be read (mutants_unjudged.py).'
  mapfile -t rust_files < "${work}/rust-files.txt"
  items="${work}/rust-items.json"
  if [ "${#rust_files[@]}" -gt 0 ]; then
    CARGO_TARGET_DIR="${work}/rust-items-target" cargo run --quiet --locked --manifest-path "${here}/rust-items/Cargo.toml" -- "${rust_files[@]}" > "${items}" \
      || stop_unjudged 'rust-items could not read the changed sources, so where the items inside a function are is not known.'
  else
    echo '{}' > "${items}"
  fi
  set +e
  unjudged="$(python3 -I -B "${here}/mutants_unjudged.py" "${diff_file}" "${listed}" "${items}" --test-code "${work}/test-code.txt")"
  unjudged_status=$?
  set -e
  if [ "${unjudged_status}" -gt 1 ]; then
    stop_unjudged "The list of the mutants could not be read (mutants_unjudged.py exit ${unjudged_status})."
  fi
  test_code="$(cat "${work}/test-code.txt")" || stop_unjudged 'The lines in code compiled for tests only could not be read (mutants_unjudged.py).'
fi
# shellcheck disable=SC2016  # the backticks are for Markdown
unjudged_text="$(printf '**Added lines no mutant is made of**: the run judges none of them, so it says nothing of them. They are under `mutants::skip` (or in code that carries it), outside every function and more than syntax (an attribute, a `use` with `as` or `*`, a discriminant, a `const`, a `static`, a macro), or under a test attribute that is not on an item (a statement, a field). A reviewer reads them.\n\n%s\n' "$(printf '%s\n' "${unjudged}" | sed 's/^/- `/; s/$/`/')")"
# shellcheck disable=SC2016  # the backticks are for Markdown
test_code_text="$(printf '**Added lines in code compiled for tests only** (`#[cfg(test)]`, `#[test]`): no mutant can be made of them, so the run says nothing of them and is not red for them. A reviewer reads them.\n\n%s\n' "$(printf '%s\n' "${test_code}" | sed 's/^/- `/; s/$/`/')")"
# What the run says beside its count: the added lines it did not judge, the lines of test code, and the files it does not reach.
notes() {
  [ -z "${unjudged}" ] || printf '\n%s\n' "${unjudged_text}"
  [ -z "${test_code}" ] || printf '\n%s\n' "${test_code_text}"
  [ -z "${outside_note}" ] || printf '\n%s\n' "${outside_note}"
}
blocked_by_unjudged() { [ "${MUTANTS_BLOCKING:-0}" = 1 ] && [ -n "${unjudged}" ]; }

# It mutates the checkout itself, one mutant at a time (and puts the file back): a copy of the tree and its build for each of several mutants
# at once filled the runner's disk. 124 is the time limit: the run is stopped with an interrupt, which cargo-mutants answers by writing
# what it has found so far. Its own statuses: 0 all caught, 2 a mutant survived, 3 a mutant timed out, 4 the unmutated tests fail.
# The Rust coreutils of ubuntu-26.04 answer 137 where GNU's answer 124 for a run that was stopped at the limit, so 137 with the clock past the limit
# is the limit (a real kill by the runner comes sooner, and stays an error). Any other status is what cargo-mutants said, whenever it said it: an
# error that comes after the limit is an error, not "not judged in time". (GNU's timeout answers 124 whatever the command said once it has stopped
# it, so an error written after the stop is not told from the limit there.)
limit_seconds="$(awk -v minutes="${MUTANTS_MINUTES:-20}" 'BEGIN { printf "%d", minutes * 60 }')"
started="${SECONDS}"
set +e
# shellcheck disable=SC2016  # $1 and $@ are the inner shell's: it changes to the workspace and runs cargo-mutants there
timeout --signal="${MUTANTS_STOP_SIGNAL:-INT}" --kill-after=2m "${MUTANTS_MINUTES:-20}m" \
  bash -c 'cd -- "$1" && shift && exec "$@"' mutants-in-diff "${root}" cargo mutants --in-diff "${mutate_diff}" --shard "${shard}" --no-shuffle \
  --in-place --timeout "${MUTANTS_TEST_SECONDS:-900}" \
  --cargo-arg=--locked --output "${work}"
status=$?
set -e
if [ "${status}" -eq 137 ] && [ $((SECONDS - started)) -ge "${limit_seconds}" ]; then status=124; fi

# The warning on the check that says how many mutants the run left, for machine-ready (a workflow command: the runner reads it from the output).
not_judged_warning() { # <how many were left> <how many there were>, or nothing when the run does not know
  if [ -n "${2:-}" ]; then
    echo "::warning title=Mutants not judged in time::$1 of $2 mutants of shard ${shard} were not judged in ${MUTANTS_MINUTES:-20} minutes"
  else
    echo "::warning title=Mutants not judged in time::none of the mutants of shard ${shard} was judged in ${MUTANTS_MINUTES:-20} minutes"
  fi
}

outcomes="${work}/mutants.out/outcomes.json"
if [ ! -f "${outcomes}" ]; then
  if [ "${status}" -eq 0 ]; then
    { printf '%s\n\nNo mutant fell to this share.\n' "${title}"; notes; } | say
    blocked_by_unjudged && exit 1
    exit 0
  fi
  if [ "${status}" -eq 124 ]; then
    # Stopped before it judged one: the planned mutants are known when cargo-mutants had listed them (mutants.json), else only that there were some.
    planned="$(jq 'length' "${work}/mutants.out/mutants.json" 2>/dev/null || true)"
    not_judged_warning "${planned}" "${planned}"
    {
      printf '%s\n\n' "${title}"
      if [ -n "${planned}" ]; then
        printf '**Not judged in time: %s of %s mutants** (the run was stopped after %s minutes, before it judged one).\n' "${planned}" "${planned}" "${MUTANTS_MINUTES:-20}"
      else
        printf '**Not judged in time: all the mutants of the share** (the run was stopped after %s minutes, before it judged one).\n' "${MUTANTS_MINUTES:-20}"
      fi
      notes
    } | say
    blocked_by_unjudged && exit 1
    exit 0
  fi
  printf '%s\n\nNo mutant was judged (cargo-mutants exit %s).\n' "${title}" "${status}" | say
  exit 1
fi

judged="$(jq '.total_mutants' "${outcomes}")"
planned="$(jq 'length' "${work}/mutants.out/mutants.json")"
counts="$(jq -r '"\(.caught) caught, \(.missed) survived, \(.timeout) timed out, \(.unviable) did not compile"' "${outcomes}")"
named() { jq -r --arg kind "$1" --arg shown "${shown}" '.outcomes[] | select(.summary == $kind) | "- `" + $shown + .scenario.Mutant.name + "`"' "${outcomes}"; }
survivors="$(named MissedMutant)"
timeouts="$(named Timeout)"
# What each judged mutant cost (its build and its tests, in seconds, the longest first): the number of shards is set from these (mutants-shards.sh).
# shellcheck disable=SC2016  # the backticks are for Markdown
costs="$(jq -r --arg shown "${shown}" '
  def secs: if type == "number" then . elif type == "object" then (.secs // 0) + ((.nanos // 0) / 1e9) else 0 end;
  [.outcomes[] | select(.scenario | type == "object")
   | {name: ($shown + .scenario.Mutant.name), summary: .summary, seconds: ([.phase_results[]?.duration | secs] | add // 0)}]
  | sort_by(-.seconds) | .[] | "| `\(.name)` | \(.summary) | \(.seconds | floor) |"' "${outcomes}")"

{
  printf '%s\n\n%s of %s mutants judged (%s)' "${title}" "${judged}" "${planned}" "${counts}"
  printf '.\n\n'
  if [ "${status}" -eq 124 ]; then
    printf '**Not judged in time: %s of %s mutants** (the run was stopped after %s minutes). That is not a failure: no survivor is no answer for them, so a reviewer reads what they decide.\n\n' "$((planned - judged))" "${planned}" "${MUTANTS_MINUTES:-20}"
  fi
  if [ "${status}" -ne 0 ] && [ "${status}" -ne 2 ] && [ "${status}" -ne 3 ] && [ "${status}" -ne 124 ]; then
    printf '**cargo-mutants stopped on an error (exit %s), so this is not a complete answer.**\n\n' "${status}"
  elif [ "${status}" -eq 0 ]; then
    printf 'Every mutant that compiled was caught by a test.\n'
  fi
  if [ -n "${survivors}" ]; then
    printf '**Survivors**: a change to the line that no test notices. A test is missing, or the line decides nothing (then name the mutant in .cargo/mutants.toml, with the reason).\n\n%s\n\n' "${survivors}"
  fi
  if [ -n "${timeouts}" ]; then
    printf '**Timeouts**: the tests did not end in %s seconds with the line changed.\n\n%s\n' "${MUTANTS_TEST_SECONDS:-900}" "${timeouts}"
  fi
  if [ -n "${costs}" ]; then
    printf '\n**Time of each judged mutant** (its build and its tests, in seconds):\n\n| mutant | result | seconds |\n| --- | --- | --- |\n%s\n' "${costs}"
  fi
  notes
} | say

# A run that broke is red even when it only reports: nobody should read an empty list as a clean one.
case "${status}" in 0 | 2 | 3 | 124) ;; *) exit 1 ;; esac
[ "${status}" -ne 124 ] || not_judged_warning "$((planned - judged))" "${planned}"
if [ "${MUTANTS_BLOCKING:-0}" = 1 ] && { [ -n "${survivors}" ] || [ -n "${timeouts}" ] || { [ "${status}" -ne 124 ] && [ "${judged}" -lt "${planned}" ]; }; }; then
  exit 1
fi
blocked_by_unjudged && exit 1
exit 0
