#!/usr/bin/env bash
# Fails when a pull request does not name the agent that owns it. The merge daemon tells the owner when it takes
# `merge-ready` off a pull request (a conflict with main, a red train); a pull request without an owner line
# sends that notice to the lead, who has to look for the author first, and the pull request sits out of the
# queue meanwhile.
#
#   PR_BODY='...' [PR_AUTHOR=login] [AGENTS_FILE=path] scripts/ci/check-pr-owner.sh
#
# The owner is the one scripts/ci/pr-owner.sh reads, and it must be a name of .github/agents.txt. A bot's pull
# request (a dependency update, a release) has no agent behind it and is let through.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
agents_file="${AGENTS_FILE:-$here/../../.github/agents.txt}"
author="${PR_AUTHOR:-}"

if [[ "$author" == *"[bot]" ]]; then
  echo "A bot's pull request needs no owner."
  exit 0
fi

fail() {
  echo "::error title=Pull request owner::$1"
  echo "$1" >&2
  exit 1
}
how_to_name="Write a line 'Owner: <agent name>' in the body of the pull request. A new agent's name is added to .github/agents.txt in the same pull request that first uses it."

owner="$("$here/pr-owner.sh" || true)"
[ -n "$owner" ] || fail "The body names no owner. $how_to_name"
[ -r "$agents_file" ] || fail "The list of agents ($agents_file) cannot be read."
if ! grep -qxF -- "$owner" "$agents_file"; then
  fail "'$owner' is not an agent of .github/agents.txt. $how_to_name"
fi
echo "The owner is $owner."
