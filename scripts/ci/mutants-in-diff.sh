#!/usr/bin/env bash
# Mutation testing of the Rust lines a pull request changes: cargo-mutants puts each deciding line wrong, one at a time, and runs the tests,
# which must fail. A mutant they let through is a survivor, and the summary of the run names it (file, line, the change made).
#
# Report only: it exits 0 whatever it finds, unless MUTANTS_BLOCKING=1, which exits 1 when a mutant survived or timed out, or when the run
# stopped at its time limit with mutants left unjudged ("no survivor" is no answer then).
#   usage: scripts/ci/mutants-in-diff.sh [base]      base is what the pull request goes to (default: origin/$GITHUB_BASE_REF, else origin/main)
#   MUTANTS_SHARD    k/n, k from 0: the share of the mutants this run takes, so that several runs split a large change (default 0/1)
#   MUTANTS_MINUTES  the run stops after this long, and the summary says how many mutants it left (default 20)
#   MUTANTS_TEST_SECONDS  how long the tests of one mutant may take before it counts as a timeout (default 900)
#   MUTANTS_STOP_SIGNAL  what stops the run at its time limit (default INT, which cargo-mutants answers by writing what it has judged)
#   MUTANTS_DIFF     a diff to read instead of the pull request's own
#   MUTANTS_WORK     where the run writes (default target/mutants-run)
set -euo pipefail

base="${1:-origin/${GITHUB_BASE_REF:-main}}"
shard="${MUTANTS_SHARD:-0/1}"
work="${MUTANTS_WORK:-target/mutants-run}"
title="### Mutation testing of the Rust lines changed (shard ${shard}, report only)"
mkdir -p "${work}"

say() {
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then tee -a "${GITHUB_STEP_SUMMARY}"; else cat; fi
}

diff_file="${MUTANTS_DIFF:-${work}/changes.diff}"
if [ -z "${MUTANTS_DIFF:-}" ]; then
  git diff --no-color "${base}...HEAD" -- '*.rs' > "${diff_file}"
fi
if [ ! -s "${diff_file}" ]; then
  printf '%s\n\nThis pull request changes no Rust line.\n' "${title}" | say
  exit 0
fi

# It mutates the checkout itself, one mutant at a time (and puts the file back): a copy of the tree and its build for each of several mutants
# at once filled the runner's disk. 124 is the time limit: the run is stopped with an interrupt, which cargo-mutants answers by writing
# what it has found so far. Its own statuses: 0 all caught, 2 a mutant survived, 3 a mutant timed out, 4 the unmutated tests fail.
# The time limit is known by the clock, not by `timeout`'s status: the Rust coreutils of ubuntu-26.04 answer 137 where GNU's answer 124, so an
# error status after the limit has passed is the limit (a real kill by the runner comes sooner, and stays an error).
limit_seconds="$(awk -v minutes="${MUTANTS_MINUTES:-20}" 'BEGIN { printf "%d", minutes * 60 }')"
started="${SECONDS}"
set +e
timeout --signal="${MUTANTS_STOP_SIGNAL:-INT}" --kill-after=2m "${MUTANTS_MINUTES:-20}m" \
  cargo mutants --in-diff "${diff_file}" --shard "${shard}" --no-shuffle \
  --in-place --timeout "${MUTANTS_TEST_SECONDS:-900}" \
  --cargo-arg=--locked --output "${work}"
status=$?
set -e
case "${status}" in 0|2|3|4) ;; *) [ $((SECONDS - started)) -ge "${limit_seconds}" ] && status=124 ;; esac

outcomes="${work}/mutants.out/outcomes.json"
if [ ! -f "${outcomes}" ]; then
  if [ "${status}" -eq 0 ]; then
    printf '%s\n\nNo mutant fell to this share.\n' "${title}" | say
    exit 0
  fi
  printf '%s\n\nNo mutant was judged (cargo-mutants exit %s).\n' "${title}" "${status}" | say
  exit 1
fi

judged="$(jq '.total_mutants' "${outcomes}")"
planned="$(jq 'length' "${work}/mutants.out/mutants.json")"
counts="$(jq -r '"\(.caught) caught, \(.missed) survived, \(.timeout) timed out, \(.unviable) did not compile"' "${outcomes}")"
named() { jq -r --arg kind "$1" '.outcomes[] | select(.summary == $kind) | "- `" + .scenario.Mutant.name + "`"' "${outcomes}"; }
survivors="$(named MissedMutant)"
timeouts="$(named Timeout)"
# What each judged mutant cost (its build and its tests, in seconds, the longest first): the number of shards is set from these (mutants-shards.sh).
# shellcheck disable=SC2016  # the backticks are for Markdown
costs="$(jq -r '
  def secs: if type == "number" then . elif type == "object" then (.secs // 0) + ((.nanos // 0) / 1e9) else 0 end;
  [.outcomes[] | select(.scenario | type == "object")
   | {name: .scenario.Mutant.name, summary: .summary, seconds: ([.phase_results[]?.duration | secs] | add // 0)}]
  | sort_by(-.seconds) | .[] | "| `\(.name)` | \(.summary) | \(.seconds | floor) |"' "${outcomes}")"

{
  printf '%s\n\n%s of %s mutants judged (%s)' "${title}" "${judged}" "${planned}" "${counts}"
  [ "${status}" -eq 124 ] && printf ', **the run was stopped after %s minutes**' "${MUTANTS_MINUTES:-20}"
  printf '.\n\n'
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
} | say

# A run that broke is red even when it only reports: nobody should read an empty list as a clean one.
case "${status}" in 0 | 2 | 3 | 124) ;; *) exit 1 ;; esac
if [ "${MUTANTS_BLOCKING:-0}" = 1 ] && { [ -n "${survivors}" ] || [ -n "${timeouts}" ] || [ "${judged}" -lt "${planned}" ]; }; then
  exit 1
fi
exit 0
