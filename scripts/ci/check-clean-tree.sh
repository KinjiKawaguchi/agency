#!/bin/bash
# Fails when the checked-out tree is not as it was checked out: a tracked file changed, or a file was left that no .gitignore names. A test run
# changes no tracked file: one that rewrites testdata/ or a spec file and then compares the file with what it just wrote passes a check that should
# have failed, and a new test file is not read by a reviewer when the machine that sets merge-ready took it for test-only (agency#1864).
#
# The jobs run it from the commit, not from the tree, with git and bash by their absolute path:
#   /usr/bin/git show "$GITHUB_SHA:scripts/ci/check-clean-tree.sh" | /bin/bash
# so that a test that rewrites this file or puts a git of its own on the PATH cannot answer for the check. The tree is compared with the commit
# that was checked out ($GITHUB_SHA; HEAD when it is not set) through an index made from that commit, not the index of the checkout: so a commit
# made by the tests, and a file marked assume-unchanged or skip-worktree, still show. A .gitignore the tests added and a line in .git/info/exclude
# are failures on their own, since they hide files from git status.
#
# The limit (scripts/ci/machine-ready.md): a test that runs in the same job can still work against the check on purpose (BASH_ENV, a changed
# environment, the checked-out git objects). The check stops an accident and a plain rewrite, not an author who means to get round it.
# Usage: check-clean-tree.sh [directory]   (default: the current one)
set -euo pipefail
export PATH=/usr/bin:/bin
cd "${1:-.}"
fail() {
  echo "A test run changed the checked-out tree: $1"
  [ -z "${2:-}" ] || printf '%s\n' "$2" | sed 's/^/  /'
  echo "Fix the test so that it writes outside the tree (a temporary directory), or name the file in a .gitignore when it is a build product."
  exit 1
}
expected="${GITHUB_SHA:-$(git rev-parse HEAD)}"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export GIT_INDEX_FILE="$scratch/index"
git read-tree "$expected"
# A path with a newline or another odd character is written by git in quotes (without -z), and the lines are indented, so that no file name
# starts a line where the runner reads a workflow command. A configured excludes file and a file mode setting are not taken from the checkout.
changed="$(git -c core.excludesFile=/dev/null -c core.fileMode=true status --porcelain --untracked-files=all)"
[ -z "$changed" ] || fail "a tracked file changed or was committed (M, D, A), or a file was left that no .gitignore names (??):" "$changed"
if [ -f .git/info/exclude ] && grep -qvE '^[[:space:]]*(#|$)' .git/info/exclude; then
  fail "a line was added to .git/info/exclude, which hides files from git status:" "$(grep -vE '^[[:space:]]*(#|$)' .git/info/exclude)"
fi
# A .gitignore the commit does not have: build folders keep their own (node_modules, target) and are not looked into.
added="$(comm -23 \
  <(find . -name .gitignore -not -path './.git/*' -not -path '*/node_modules/*' -not -path './target/*' | sed 's|^\./||' | sort) \
  <(git ls-files -- .gitignore '*/.gitignore' | sort))"
[ -z "$added" ] || fail "a .gitignore was added, which hides files from git status:" "$added"
