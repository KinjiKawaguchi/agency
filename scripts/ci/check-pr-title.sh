#!/usr/bin/env bash
# Fails when a pull request's title is not a Conventional Commit, or when a breaking change does not name the
# boundary it breaks. Releases are made from the titles of merged pull requests (docs/releasing.md): a title
# that release-please cannot read gives no release and no changelog line, and nobody notices.
#
#   PR_TITLE='feat(node): ...' PR_BODY='...' [PR_AUTHOR=login] scripts/ci/check-pr-title.sh
#   PR_REPO=owner/repo PR_NUMBER=7 GH_TOKEN=... [PR_AUTHOR=login] scripts/ci/check-pr-title.sh
#
# The title and the body come in the environment, never on a command line or in a shell expansion, because
# they are text anyone can write. With PR_NUMBER the script reads the title and the body of the pull request as
# they are now, from the API: a rerun of an earlier run replays the event of that run, whose title is the one
# the pull request had then, so the event's text is not the pull request's. The API is asked three times
# (PR_FETCH_PAUSE seconds apart, 5 by default); a text that cannot be read fails the check, and the event's text
# is never taken in its place.
#
# - Title: `<type>(<scope>)!: <description>`, the scope and the `!` optional, at most 70 characters (counted
#   as characters, not bytes). A title that GitHub's revert button writes, `Revert "<such a title>"`, is let
#   through (the glossary counts it apart), and the length is counted without the `Revert` around it. A
#   bot's title (a dependency update) is not held to the length.
# - Breaking: a `!` in the title, or a body line `BREAKING CHANGE: ...` (or `BREAKING-CHANGE:`), calls for a
#   body line `BREAKING CHANGE: <boundary>: <what changes>`, and the boundary is one of the contracts of
#   docs/compatibility.md or `data`. release-please copies that line into the changelog.
set -euo pipefail
# The length is in characters: a title in Japanese must not count three bytes for each one.
export LC_ALL=C.UTF-8

author="${PR_AUTHOR:-}"

if [ -n "${PR_NUMBER:-}" ]; then
  repository="${PR_REPO:?PR_REPO is not set}"
  live=''
  for attempt in 1 2 3; do
    live="$(gh api "repos/${repository}/pulls/${PR_NUMBER}" --jq '[.title, (.body // "")]' 2>/dev/null)" && break
    [ "$attempt" -lt 3 ] && sleep "${PR_FETCH_PAUSE:-5}"
  done
  if [ -z "$live" ]; then
    echo "::error title=Pull request title::The title and the body of pull request #${PR_NUMBER} could not be read from the API, so they were not checked."
    echo "The title and the body of pull request #${PR_NUMBER} could not be read from the API." >&2
    exit 1
  fi
  title="$(jq -r '.[0]' <<<"$live")"
  body="$(jq -r '.[1]' <<<"$live")"
else
  title="${PR_TITLE:?PR_TITLE is not set}"
  body="${PR_BODY:-}"
fi

types='feat|fix|perf|refactor|docs|test|build|ci|style|chore|revert'
boundaries='federation|signed text|team runtime|client API|data'
max_length=70

errors=()
add_error() { errors+=("$1"); }

# The title that is held to the rules: a revert's own title is the one inside `Revert "..."`.
checked="$title"
if [[ "$title" =~ ^Revert\ \"(.+)\"$ ]]; then
  checked="${BASH_REMATCH[1]}"
fi

conventional="^($types)(\\(([a-z0-9][a-z0-9._/-]*)\\))?(!)?: [^[:space:]].*$"
is_breaking=false
if [[ ! "$checked" =~ $conventional ]]; then
  add_error "The title is not a Conventional Commit: '<type>(<scope>)!: <description>', where the type is one of ${types//|/, } and the scope and the '!' are optional."
else
  [ -n "${BASH_REMATCH[4]}" ] && is_breaking=true
  if [ "${#checked}" -gt "$max_length" ] && [[ "$author" != *"[bot]" ]]; then
    add_error "The title is ${#checked} characters long; the limit is $max_length."
  fi
fi

breaking_lines="$(printf '%s\n' "$body" | grep -E '^BREAKING[ -]CHANGE:' || true)"
[ -n "$breaking_lines" ] && is_breaking=true

if [ "$is_breaking" = true ]; then
  # The keyword is exact (release-please copies only that into the changelog); the boundary may be in any case.
  named="$(printf '%s\n' "$body" | sed -nE 's/^BREAKING[ -]CHANGE: //p' | grep -ciE "^($boundaries): [^[:space:]]" || true)"
  if [ "$named" -eq 0 ]; then
    add_error "A breaking change names its boundary in the body, on a line of its own: 'BREAKING CHANGE: <boundary>: <what changes>', where the boundary is one of ${boundaries//|/, } (docs/compatibility.md)."
  fi
fi

if [ "${#errors[@]}" -gt 0 ]; then
  echo "Pull request title: $title" >&2
  for message in "${errors[@]}"; do
    echo "::error title=Pull request title::$message"
    echo "$message" >&2
  done
  exit 1
fi
echo "The title and the breaking-change footer are fine."
