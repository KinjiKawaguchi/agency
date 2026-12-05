#!/usr/bin/env bash
# The commit a nightly or hand-started mutation run reads the change against: the lines the checked-out tree added since it are the lines the run
# puts wrong (scripts/ci/mutants-in-diff.sh and web/scripts/mutate-diff.ts take it where a pull request run takes its base branch).
#
#   usage: scripts/ci/mutation-base.sh [requested]
#   requested   a commit, branch or tag to read the change against (the `base` input of a run by hand); empty is the default
#   default     the last commit of origin/main made before MUTATION_WINDOW_HOURS (default 24) ago: the change of the last day
#   MUTATION_MAIN   what the default is read from (default origin/main)
# Prints the full hash. A requested base that is no commit, and a main with nothing older than the window, fail the run: a base that is guessed
# would judge the wrong lines and still look like a result.
set -euo pipefail

requested="${1:-}"
hours="${MUTATION_WINDOW_HOURS:-24}"
main="${MUTATION_MAIN:-origin/main}"

case "${hours}" in *[!0-9]* | '') echo "mutation-base: MUTATION_WINDOW_HOURS is a whole number of hours" >&2; exit 2 ;; esac

if [ -n "${requested}" ]; then
  if ! git rev-parse --verify --quiet --end-of-options "${requested}^{commit}"; then
    echo "mutation-base: '${requested}' is not a commit of this repository" >&2
    exit 2
  fi
  exit 0
fi

found="$(git rev-list -1 --before="${hours} hours ago" "${main}")"
if [ -z "${found}" ]; then
  echo "mutation-base: ${main} has no commit older than ${hours} hours" >&2
  exit 1
fi
printf '%s\n' "${found}"
