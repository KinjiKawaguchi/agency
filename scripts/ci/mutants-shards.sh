#!/usr/bin/env bash
# How many shards a pull request's mutation run needs (agency#1900). One mutant takes 10 to 200 seconds with the tests of its own crate, and 8 to 11 minutes
# more when the tests of the whole workspace judge it again, and a shard stops at its time limit, so a fixed number of shards judged 1 to 4 mutants of a large change and left the rest: the check
# was red and said nothing. This counts the mutants of the change, as scripts/ci/mutants-in-diff.sh will take them, and prints the shards that
# judge them, one share each:
#
#   shards=["0/3","1/3","2/3"]      the matrix of the shard job (fromJSON), `k/n` with k from 0
#   planned=5                       the mutants of the change
#   left=0                          the mutants that no shard has room for (the most shards there may be, times the mutants one takes)
#
#   usage: scripts/ci/mutants-shards.sh [base]      base is what the pull request goes to (default: origin/$GITHUB_BASE_REF, else origin/main)
#   MUTANTS_PER_SHARD  how many mutants one shard is given (default 2)
#   MUTANTS_MAX_SHARDS the most shards there may be, so that the runners are left for the required checks (default 12)
#   MUTANTS_DIFF       a diff to read instead of the pull request's own
# A change with no Rust line, and one with no mutant, is one empty share. A count that cannot be read fails the run: it is not guessed.
set -euo pipefail

base="${1:-origin/${GITHUB_BASE_REF:-main}}"
per_shard="${MUTANTS_PER_SHARD:-2}"
max_shards="${MUTANTS_MAX_SHARDS:-12}"
work="$(mktemp -d)"
trap 'rm -rf "${work:?}"' EXIT

case "${per_shard}${max_shards}" in *[!0-9]* | '') echo "mutants-shards: MUTANTS_PER_SHARD and MUTANTS_MAX_SHARDS are whole numbers" >&2; exit 2 ;; esac
if [ "${per_shard}" -lt 1 ] || [ "${max_shards}" -lt 1 ]; then echo "mutants-shards: both must be at least 1" >&2; exit 2; fi

diff_file="${MUTANTS_DIFF:-${work}/changes.diff}"
if [ -z "${MUTANTS_DIFF:-}" ]; then
  git diff --no-color "${base}...HEAD" -- '*.rs' > "${diff_file}"
fi

planned=0
if [ -s "${diff_file}" ]; then
  list="${work}/list"
  cargo mutants --list --in-diff "${diff_file}" > "${list}"
  planned="$(grep -c . "${list}" || true)"
fi

count=$(((planned + per_shard - 1) / per_shard))
[ "${count}" -ge 1 ] || count=1
[ "${count}" -le "${max_shards}" ] || count="${max_shards}"
left=$((planned - count * per_shard))
[ "${left}" -ge 0 ] || left=0

shards="$(awk -v n="${count}" 'BEGIN { printf "["; for (k = 0; k < n; k++) printf "%s\"%d/%d\"", (k ? "," : ""), k, n; printf "]" }')"
printf 'shards=%s\nplanned=%s\nleft=%s\n' "${shards}" "${planned}" "${left}"

{
  printf '### Mutation testing of the Rust lines changed: the share of each run\n\n'
  printf '%s mutants, in %s shards of up to %s (at most %s shards).\n' "${planned}" "${count}" "${per_shard}" "${max_shards}"
  if [ "${left}" -gt 0 ]; then
    printf '\n**%s mutants fit no shard:** a change this large is judged in part here, and the checks of its shards say how many each judged.\n' "${left}"
  fi
} >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
