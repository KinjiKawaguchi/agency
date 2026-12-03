#!/bin/bash
# Fails when the checked-out tree is not as it was checked out: a tracked file changed, or a file was left that no .gitignore names. A test run
# changes no tracked file: one that rewrites testdata/ or a spec file and then compares the file with what it just wrote passes a check that should
# have failed, and a new test file is not read by a reviewer when the machine that sets merge-ready took it for test-only (agency#1864).
# Usage: check-clean-tree.sh [directory]   (default: the current one)
set -euo pipefail
cd "${1:-.}"
# Without -z git writes a path with a newline or another odd character in quotes, and the lines are indented, so that no file name starts a line
# where the runner reads a workflow command.
changed="$(git status --porcelain --untracked-files=all)"
if [ -n "$changed" ]; then
  echo "A test run changed the checked-out tree. A tracked file changed (M, D), or a file was left that no .gitignore names (??):"
  printf '%s\n' "$changed" | sed 's/^/  /'
  echo "Fix the test so that it writes outside the tree (a temporary directory), or name the file in a .gitignore when it is a build product."
  exit 1
fi
