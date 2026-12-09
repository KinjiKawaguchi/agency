#!/bin/bash
# Posts the week's list of tests that passed only on a retry as a comment on a standing issue, so that
# retries do not hide flakes for good. The list is read from the reports CI keeps of them: a test job that had a
# flake keeps its lines as the artifact `flaky-<name>` or `flaky-<name>-<part>` for 14 days (the flaky-summary
# action), and this script asks for each of those names, so that it reads the jobs that had a flake, not every run.
#
#   scripts/ci/flaky-weekly.sh <owner/name> <issue number> [--days 7] [--dry-run]
#
# --dry-run prints the comment instead of posting it. Needs `gh` (logged in, or GH_TOKEN), `jq` and `unzip`.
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

# The artifacts the test jobs keep: the name of each report, with the parts of a job in parts. scripts/test/test_flaky_artifacts.py checks that this is
# what the workflows' flaky-summary steps upload.
ARTIFACTS="flaky-rust-1 flaky-rust-2 flaky-rust-3 flaky-rust-4 flaky-web-1 flaky-web-2 flaky-e2e-1 flaky-e2e-2 flaky-e2e-3 flaky-e2e-4 flaky-macos"

# Who a flaky test is handed to, from the runner that reported it. These are roles, not people.
owner_of() {
  case "$1" in
    rust:*) echo "the node team" ;;
    web:* | e2e:*) echo "the client team (web)" ;;
    *) echo "the lead" ;;
  esac
}

# A read of GitHub into a file that ends in a server error (HTTP 5xx) is made again, up to three times in all, GH_RETRY_PAUSE seconds apart (10 by
# default). After the third it returns SERVER_ERRORS, so that the caller can leave out what it could not read; any other failure returns gh's status at
# once. Either way gh's words are said, with the read they are of.
SERVER_ERRORS=75
gh_read() {
  local into="$1" attempt errors status
  shift
  errors="$(mktemp)"
  for attempt in 1 2 3; do
    [ "$attempt" -eq 1 ] || sleep "${GH_RETRY_PAUSE:-10}"
    status=0
    gh api "$@" > "$into" 2>"$errors" || status=$?
    if [ "$status" -eq 0 ]; then
      rm -f "$errors"
      return 0
    fi
    grep -Eq 'HTTP 5[0-9][0-9]' "$errors" || break
  done
  echo "reading $1: $(cat "$errors")" >&2
  if grep -Eq 'HTTP 5[0-9][0-9]' "$errors"; then status=$SERVER_ERRORS; fi
  rm -f "$errors"
  return "$status"
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
rows="$work/rows" unread=""
touch "$rows"
for name in $ARTIFACTS; do
  # The list of a name is short (a report is kept only when a job had a flake), so it is read whole; one that GitHub cannot give ends the script,
  # since the week would be listed without that part's flakes and not say so.
  gh_read "$work/list" "repos/$repo/actions/artifacts" --method GET -f "name=$name" -f per_page=100 --paginate
  jq -r --arg since "${since}T00:00:00Z" \
    '.artifacts[] | select(.expired | not) | select(.created_at >= $since) | [.id, .workflow_run.head_branch, .workflow_run.id] | @tsv' "$work/list" \
    > "$work/found"
  while IFS=$'\t' read -r id branch run; do
    url="https://github.com/$repo/actions/runs/$run"
    status=0
    gh_read "$work/report.zip" "repos/$repo/actions/artifacts/$id/zip" || status=$?
    if [ "$status" -eq "$SERVER_ERRORS" ]; then
      unread="$unread $url"
      continue
    fi
    [ "$status" -eq 0 ] || exit "$status"
    unzip -p "$work/report.zip" | while IFS= read -r line; do
      printf '%s\t%s\t%s\n' "$line" "$branch" "$url"
    done >> "$rows"
  done < "$work/found"
done

body="$work/body"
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
    echo "**Reports not read:** GitHub answered a server error three times for the report of these runs, so a test that was flaky only in them is not in the list:"
    tr ' ' '\n' <<<"${unread# }" | sort -u | sed 's/^/- /'
  fi
} > "$body"

if [ "$dry" -eq 1 ]; then
  cat "$body"
else
  gh issue comment "$issue" --repo "$repo" --body-file "$body"
fi
