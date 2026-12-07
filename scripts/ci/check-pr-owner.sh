#!/usr/bin/env bash
# Fails when a pull request does not name the agent that owns it. The merge daemon tells the owner when it takes
# `merge-ready` off a pull request (a conflict with main, a red train); a pull request without an owner line
# sends that notice to the lead, who has to look for the author first, and the pull request sits out of the
# queue meanwhile.
#
#   PR_BODY='...' [PR_AUTHOR=login] [PR_HEAD_REF=branch] [AGENTS_FILE=path] scripts/ci/check-pr-owner.sh
#   PR_REPO=owner/repo PR_NUMBER=7 GH_TOKEN=... [PR_AUTHOR=login] [PR_HEAD_REF=branch] [AGENTS_FILE=path] scripts/ci/check-pr-owner.sh
#
# The body is text anyone can write: it comes in the environment, never on a command line. With PR_NUMBER the script
# reads the body of the pull request as it is now, from the API: a rerun of an earlier run replays the event of that
# run, whose body is the one the pull request had then (check-pr-title.sh does the same for the title). The API is asked
# three times (PR_FETCH_PAUSE seconds apart, 5 by default); a body that cannot be read fails the check, and the event's
# body is never taken in its place.
#
# The owner is the one scripts/ci/pr-owner.sh reads, and it must be a name of .github/agents.txt. A pull request that
# no agent writes is let through, by who opened it and never by what its body says: the author's login ends in [bot]
# (release-please and the release snapshot, which the workflow's token opens, Renovate, Dependabot), or its branch is
# one of the merge daemon's and the lead's trains (`train/`). Everything else, an agent's or a person's, needs the line.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
agents_file="${AGENTS_FILE:-$here/../../.github/agents.txt}"
author="${PR_AUTHOR:-}"

head_ref="${PR_HEAD_REF:-}"

if [[ "$author" == *"[bot]" ]]; then
  echo "A bot's pull request needs no owner."
  exit 0
fi
if [[ "$head_ref" == train/* ]]; then
  echo "A train's pull request needs no owner."
  exit 0
fi

fail() {
  echo "::error title=Pull request owner::$1"
  echo "$1" >&2
  exit 1
}

if [ -n "${PR_NUMBER:-}" ]; then
  repository="${PR_REPO:?PR_REPO is not set}"
  fetched=false
  body=''
  for attempt in 1 2 3; do
    if body="$(gh api "repos/${repository}/pulls/${PR_NUMBER}" --jq '.body // ""' 2>/dev/null)"; then
      fetched=true
      break
    fi
    [ "$attempt" -lt 3 ] && sleep "${PR_FETCH_PAUSE:-5}"
  done
  "$fetched" || fail "The body of pull request #${PR_NUMBER} could not be read from the API, so its owner was not checked."
  export PR_BODY="$body"
fi
how_to_name="Write a line 'Owner: <agent name>' in the body of the pull request. A new agent's name is added to .github/agents.txt in the same pull request that first uses it."

owner="$("$here/pr-owner.sh" || true)"
[ -n "$owner" ] || fail "The body names no owner. $how_to_name"
[ -r "$agents_file" ] || fail "The list of agents ($agents_file) cannot be read."
if ! grep -qxF -- "$owner" "$agents_file"; then
  fail "'$owner' is not an agent of .github/agents.txt. $how_to_name"
fi
echo "The owner is $owner."
