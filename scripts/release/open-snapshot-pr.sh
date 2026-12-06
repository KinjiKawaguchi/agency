#!/bin/bash
# Opens the pull request that keeps what a release wrote, once scripts/release/snapshot-data.sh has made
# testdata/releases/<tag>/ in the working tree (docs/releasing.md, "Keeping what the release wrote"): it drops the snapshots the
# policy no longer keeps (scripts/release/drop-old-snapshots.sh), commits that directory and the removals to test/keep-data-<tag> and opens "test: keep the data of <tag>" with the label fix-main, so that the
# merge daemon takes it while main is red for want of it, and runs pr.yml on the branch, since a pull request opened with the
# workflow's own token starts no checks (the workflow runs pr.yml on the branch in a job of its own: this script says the branch
# in the step output `branch`). Nothing new in the directory (it is kept already) opens nothing and says no branch. A branch that
# exists is not pushed again, and the pull request is made if it is missing, so that a rerun finishes what a run that stopped
# half way began. usage:
#
#   scripts/release/open-snapshot-pr.sh <tag>
#
# Environment: GH_TOKEN (the token that pushes the branch and opens the pull request; it is
# given to the one push and kept in no git configuration) and GH_REPO, as gh reads them.
set -euo pipefail

tag="${1:?usage: $0 <tag, such as v0.8.0>}"
grep -qE '^v[0-9]+\.[0-9]+\.[0-9]+$' <<<"$tag" || { echo "$tag is not the tag of a release of the node (vX.Y.Z)" >&2; exit 1; }
repository="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repository"
directory="testdata/releases/$tag"
branch="test/keep-data-$tag"

# Does the branch exist? `ls-remote --exit-code` says 2 for none, and anything else that fails (128: no reach to the remote) is an error and
# not "none", which would push over a branch that exists.
status=0
git ls-remote --exit-code --heads origin "$branch" >/dev/null 2>&1 || status=$?
case "$status" in
  0) must_push=false ;;
  2) must_push=true ;;
  *) echo "could not ask the remote for $branch (ls-remote exited $status)" >&2; exit 1 ;;
esac

if [ "$must_push" = true ]; then
  if [ -z "$(git status --porcelain -- "$directory")" ]; then
    echo "$directory has nothing to add: the data of $tag is kept already"
    exit 0
  fi
  # The snapshots the policy no longer keeps go in the same pull request as the one of the release that makes them older.
  dropped="$(scripts/release/drop-old-snapshots.sh)"
  git config user.name "github-actions[bot]"
  git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
  git switch --quiet -c "$branch"
  git add -A -- testdata/releases
  message=(-m "test: keep the data of $tag")
  if [ -n "$dropped" ]; then
    message+=(-m "Drops the snapshots the policy no longer keeps (docs/releasing.md): $(sed 's/^dropped //' <<<"$dropped" | tr '\n' ' ')")
  fi
  git commit --quiet "${message[@]}"

  # The token goes to this one push as a header and is written nowhere: a later step cannot read it from .git/config. The header holds the
  # token in base64, which the runner does not mask by itself.
  encoded="$(printf 'x-access-token:%s' "${GH_TOKEN:?GH_TOKEN is not set}" | base64 | tr -d '\n')"
  echo "::add-mask::$encoded"
  git -c "http.extraheader=AUTHORIZATION: basic $encoded" push --quiet origin "$branch"
else
  echo "the branch $branch exists already: the push is not made again; the pull request is made if it is missing"
fi

# A run that stopped after the push leaves a branch with no pull request, and main red: each step below is made when it is missing, so that
# a rerun finishes what the first run began.
if [ "$(gh pr list --head "$branch" --state all --json number --jq length)" = 0 ]; then
  read -r -d '' body <<BODY || true
## Why
Upgrades are forward-only, so every later build must read what $tag wrote and answered (docs/compatibility.md, "Checks in CI"). Until the newest tag has its \`$directory/\`, the \`release-snapshot\` job fails on every push to main, and while main is red the merge daemon takes only \`fix-main\` pull requests.

## What
\`scripts/release/snapshot-data.sh $tag\`, run by the release flow: the tag's client answers, and the data directories of two throwaway nodes of that build (test keys made by the run; nothing of a real node).

Each release also drops the snapshots of the minor releases older than the two before it (\`scripts/release/drop-old-snapshots.sh\`, docs/releasing.md); \`scripts/check-vectors-append-only.sh\` takes that removal without a line.

This pull request was opened by the workflow's own token, which starts no checks, so the release flow runs \`pr.yml\` on its branch (\`workflow_dispatch\`): its check \`pr-result\` reports on this head. If none appears, close the pull request and reopen it (\`gh pr close\` and \`gh pr reopen\`), as for the release pull request. Merge it after a reviewer's go.
BODY
  gh pr create --base main --head "$branch" --title "test: keep the data of $tag" --label fix-main --body "$body"
else
  echo "a pull request from $branch exists already"
fi

# The branch is told to the next job, which runs pr.yml on it: a pull request opened with the workflow's own token starts no checks, and the job
# that holds this token's write scopes must not also start workflows.
if [ -n "${GITHUB_OUTPUT:-}" ]; then
  echo "branch=$branch" >> "$GITHUB_OUTPUT"
fi
