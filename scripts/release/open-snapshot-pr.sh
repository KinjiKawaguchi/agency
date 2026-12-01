#!/bin/bash
# Opens the pull request that keeps what a release wrote, once scripts/release/snapshot-data.sh has made
# testdata/releases/<tag>/ in the working tree (docs/releasing.md, "Keeping what the release wrote"): it commits
# that directory to test/keep-data-<tag> and opens "test: keep the data of <tag>" with the label fix-main, so that the
# merge daemon takes it while main is red for want of it. Nothing new in the directory (it is kept already), or a
# branch of that name that exists, opens nothing. usage:
#
#   scripts/release/open-snapshot-pr.sh <tag>
#
# Environment: GH_TOKEN (the token that pushes the branch, opens the pull request and runs ci.yml on the branch; it is
# given to the one push and kept in no git configuration) and GH_REPO, as gh reads them.
set -euo pipefail

tag="${1:?usage: $0 <tag, such as v0.8.0>}"
printf '%s' "$tag" | grep -qE '^v[0-9]+\.[0-9]+\.[0-9]+$' || { echo "$tag is not the tag of a release of the node (vX.Y.Z)" >&2; exit 1; }
repository="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repository"
directory="testdata/releases/$tag"
branch="test/keep-data-$tag"

if [ -z "$(git status --porcelain -- "$directory")" ]; then
  echo "$directory has nothing to add: the data of $tag is kept already"
  exit 0
fi
if git ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1; then
  echo "the branch $branch exists already: someone has opened the snapshot of $tag, or a run did and stopped before the pull request"
  exit 0
fi

git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git switch --quiet -c "$branch"
git add -- "$directory"
git commit --quiet -m "test: keep the data of $tag"

# The token goes to this one push as a header and is written nowhere: a later step cannot read it from .git/config.
header="AUTHORIZATION: basic $(printf 'x-access-token:%s' "${GH_TOKEN:?GH_TOKEN is not set}" | base64 | tr -d '\n')"
git -c "http.extraheader=$header" push --quiet origin "$branch"

read -r -d '' body <<BODY || true
## Why
Upgrades are forward-only, so every later build must read what $tag wrote and answered (docs/compatibility.md, "Checks in CI"). Until the newest tag has its \`$directory/\`, the \`release-snapshot\` job fails on every push to main, and while main is red the merge daemon takes only \`fix-main\` pull requests.

## What
\`scripts/release/snapshot-data.sh $tag\`, run by the release flow: the tag's client answers, and the data directories of two throwaway nodes of that build (test keys made by the run; nothing of a real node).

This pull request was opened by the workflow's own token, which starts no checks, so the flow ran \`ci.yml\` on its branch (\`workflow_dispatch\`): those checks report on this head. If none appears, close the pull request and reopen it (\`gh pr close\` and \`gh pr reopen\`), as for the release pull request. Merge it after a reviewer's go.
BODY
gh pr create --base main --head "$branch" --title "test: keep the data of $tag" --label fix-main --body "$body"

# A pull request opened with the workflow's own token starts no checks. A run of ci.yml that this token dispatches does start, and
# its checks report on the head of the branch, which is the pull request's head: the ten required checks are all jobs of ci.yml.
if ! gh workflow run ci.yml --ref "$branch"; then
  echo "::warning::ci.yml could not be run on $branch: close the pull request and reopen it to start its checks"
fi
