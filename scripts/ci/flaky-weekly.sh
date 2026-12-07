#!/bin/bash
# Posts the week's list of tests that passed only on a retry as a comment on a standing issue, so that
# retries do not hide flakes for good. The list is read from the warnings that CI puts on its runs
# (`Flaky test`, see scripts/ci/flaky-summary.sh): every run of the `ci` workflow of the last days, and the
# annotations of its rust, web, and e2e jobs.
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

# A read of GitHub that ends in a server error (HTTP 5xx) is made again, up to three times in all, GH_RETRY_PAUSE seconds apart (10 by default): the
# script makes thousands of reads, and one such answer would otherwise end it without the week's list. After the third it returns SERVER_ERRORS, so that
# the caller can leave out what it could not read; any other failure returns gh's status at once. Either way gh's words are said, with the read they are of.
SERVER_ERRORS=75
gh_read() {
  local attempt answer errors status
  errors="$(mktemp)"
  for attempt in 1 2 3; do
    [ "$attempt" -eq 1 ] || sleep "${GH_RETRY_PAUSE:-10}"
    status=0
    answer="$(gh api "$@" 2>"$errors")" || status=$?
    if [ "$status" -eq 0 ]; then
      rm -f "$errors"
      printf '%s\n' "$answer"
      return 0
    fi
    grep -Eq 'HTTP 5[0-9][0-9]' "$errors" || break
  done
  echo "reading $1: $(cat "$errors")" >&2
  if grep -Eq 'HTTP 5[0-9][0-9]' "$errors"; then status=$SERVER_ERRORS; fi
  rm -f "$errors"
  return "$status"
}

# A run whose jobs or annotations GitHub could not give is left out of the list and named under it, instead of ending the count; the listing of the
# runs is not, since without it nothing is known.
# Called in the script's own shell with the status of a read: true when it was read, false when the run is left out; any other failure ends the script.
unread=""
was_read() {
  local status="$1" url="$2"
  [ "$status" -eq 0 ] && return 0
  [ "$status" -eq "$SERVER_ERRORS" ] || exit "$status"
  unread="$unread $url"
  return 1
}

rows="$(mktemp)" runs="$(mktemp)" cut=""
trap 'rm -f "$rows" "$runs"' EXIT
# A pull request's checks run in pr.yml, and the run after each push to main in main.yml (and, for the week the window reaches back over, in ci.yml, the name it
# was run under).
for window in $windows; do
  for workflow in pr.yml main.yml ci.yml; do
    gh_read "repos/$repo/actions/workflows/$workflow/runs" --method GET -f "created=$window" -f per_page=100 --paginate \
      | jq -r --arg window "$window" '.total_count as $total | .workflow_runs[] | [.id, .head_branch, .html_url, $total, $window] | @tsv' >> "$runs"
  done
done
while IFS=$'\t' read -r id branch url total window; do
  [ -n "$id" ] || continue
  [ "$total" -le 1000 ] || case "$cut" in *"$window"*) ;; *) cut="$cut $window ($total runs)" ;; esac
  # The jobs that write a flaky report: named for the job of the push's workflow alone before the checks became reusable workflows, `<job of main.yml> / <job>` since,
  # and `<job of pr.yml> / <job>` in a pull request's run. A job in parts (`e2e / browser (2)`) is one of its parts.
  status=0
  answer="$(gh_read "repos/$repo/actions/runs/$id/jobs" --paginate)" || status=$?
  was_read "$status" "$url" || continue
  jobs="$(jq -r '.jobs[] | select(.name | test("^(rust|web|e2e)$|^(area-)?(rust / test|web / test|e2e / browser)( \\([^)]*\\))?$")) | .id' <<<"$answer")"
  for job in $jobs; do
    status=0
    answer="$(gh_read "repos/$repo/check-runs/$job/annotations" --paginate)" || status=$?
    was_read "$status" "$url" || continue
    jq -r --arg branch "$branch" --arg url "$url" '.[] | select(.title == "Flaky test") | [.message, $branch, $url] | @tsv' <<<"$answer" >> "$rows"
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
      where="$(awk -F'\t' -v t="$test" '$1 == t { print $2 }' "$rows" | sort -u | sed -n 1,3p | paste -sd',' - | sed 's/,/, /g')"
      echo "| \`$test\` | $times | $where | $(owner_of "$test") |"
    done
    echo
    echo "Reply to this comment with the pull request that fixes each one."
  fi
  if [ -n "$unread" ]; then
    echo
    echo "**Runs not read:** GitHub answered a server error three times for these, so a test that was flaky only in them is not in the list:"
    tr ' ' '\n' <<<"${unread# }" | sort -u | sed 's/^/- /'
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
