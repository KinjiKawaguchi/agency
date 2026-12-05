#!/bin/bash
# Posts the week's list of tests that passed only on a retry as a comment on a standing issue, so that
# retries do not hide flakes for good. The list is read from the warnings that CI puts on its runs
# (`Flaky test`, see scripts/ci/flaky-summary.sh): every run of the `pr` workflow (a pull request's checks) and of the
# `ci` workflow (a push to main, and a release's pull request) of the last days, and the annotations of their rust, web, and e2e jobs.
#
#   scripts/ci/flaky-weekly.sh <owner/name> <issue number> [--days 7] [--dry-run]
#
# --dry-run prints the comment instead of posting it. Needs `gh` (logged in, or GH_TOKEN) and `jq`.
set -euo pipefail

usage() { echo "usage: $0 <owner/name> <issue number> [--days n] [--dry-run]" >&2; exit 2; }
[ $# -ge 2 ] || usage
repo="$1" issue="$2"; shift 2
days=7 dry=0
while [ $# -gt 0 ]; do
  case "$1" in
    --days) days="${2:-}"; shift 2 ;;
    --dry-run) dry=1; shift ;;
    *) usage ;;
  esac
done
case "$issue$days" in *[!0-9]*) usage ;; esac
case "$repo" in */*) ;; *) usage ;; esac

since="$(date -u -d "$days days ago" +%F 2>/dev/null || date -u -v-"${days}"d +%F)"
today="$(date -u +%F)"

# Who a flaky test is handed to, from the runner that reported it. These are roles, not people.
owner_of() {
  case "$1" in
    rust:*) echo "the node team" ;;
    web:* | e2e:*) echo "the client team (web)" ;;
    *) echo "the lead" ;;
  esac
}

# GitHub returns at most 1,000 runs for one listing by date, however many there are (a busy day of this repository
# has more: 1,288 on 11-28), so the runs are listed for each six hours, and a window that says it holds more than that
# is named in the comment instead of being cut off without a word.
now="$(date -u +%FT%TZ)"
windows=""
for ago in $(seq "$days" -1 0); do
  day="$(date -u -d "$ago days ago" +%F 2>/dev/null || date -u -v-"${ago}"d +%F)"
  for hour in 00 06 12 18; do
    [ "${day}T${hour}:00:00Z" \< "$now" ] || continue
    windows="$windows ${day}T${hour}:00:00Z..${day}T$(printf '%02d' $((10#$hour + 5))):59:59Z"
  done
done

rows="$(mktemp)" runs="$(mktemp)" cut=""
trap 'rm -f "$rows" "$runs"' EXIT
# On a pull request, ci.yml runs only for a release's: its run on any other is skipped, and has no job to read.
for window in $windows; do
  for workflow in ci.yml pr.yml; do
    gh api "repos/$repo/actions/workflows/$workflow/runs" --method GET -f "created=$window" -f per_page=100 --paginate \
      | jq -r --arg window "$window" --arg workflow "$workflow" '.total_count as $total | .workflow_runs[]
          | select($workflow == "pr.yml" or .event != "pull_request" or (.head_branch // "" | startswith("release-please--")))
          | [.id, .head_branch, .html_url, $total, $window] | @tsv' >> "$runs"
  done
done
while IFS=$'\t' read -r id branch url total window; do
  [ -n "$id" ] || continue
  [ "$total" -le 1000 ] || case "$cut" in *"$window"*) ;; *) cut="$cut $window ($total runs)" ;; esac
  # The jobs that write a flaky report: named for the job of ci.yml alone before the checks became reusable workflows, `<job of ci.yml> / <job>` since,
  # and `area-<job of pr.yml> / <job>` in a run of pr.yml.
  jobs="$(gh api "repos/$repo/actions/runs/$id/jobs" --paginate | jq -r '.jobs[] | select(.name | IN("rust", "web", "e2e", "rust / test", "web / test", "e2e / browser", "area-rust / test", "area-web / test", "area-e2e / browser")) | .id')"
  for job in $jobs; do
    gh api "repos/$repo/check-runs/$job/annotations" --paginate \
      | jq -r --arg branch "$branch" --arg url "$url" '.[] | select(.title == "Flaky test") | [.message, $branch, $url] | @tsv' >> "$rows"
  done
done < "$runs"

body="$(mktemp)"
trap 'rm -f "$rows" "$runs" "$body"' EXIT
{
  echo "## Tests that passed only on a retry: $since to $today"
  echo
  if [ ! -s "$rows" ]; then
    echo "None this week: no test needed a retry in a run of CI."
  else
    echo "Each failed and then passed within a run of CI, so CI was green. Each is a flake to fix, or to hand to the owner of its code, this week."
    echo
    echo "| Test | Times | In | Handed to |"
    echo "|---|---|---|---|"
    cut -f1 "$rows" | sort | uniq -c | sort -rn | while read -r times test; do
      where="$(awk -F'\t' -v t="$test" '$1 == t { print $2 }' "$rows" | sort -u | head -n 3 | paste -sd',' - | sed 's/,/, /g')"
      echo "| \`$test\` | $times | $where | $(owner_of "$test") |"
    done
    echo
    echo "Reply to this comment with the pull request that fixes each one."
  fi
  if [ -n "$cut" ]; then
    echo
    echo "**Not every run was read:** GitHub lists at most 1,000 runs for a period, and these held more:$cut. A test that was flaky only in the runs after the first 1,000 of such a period is not in the list."
  fi
} > "$body"

if [ "$dry" -eq 1 ]; then
  cat "$body"
else
  gh issue comment "$issue" --repo "$repo" --body-file "$body"
fi
