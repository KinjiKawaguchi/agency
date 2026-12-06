#!/usr/bin/env bash
# Judges what a pull request adds to the weight of the client against the base it is made on (src/perf/growth.ts). Run after
# `npm run build` in web/, in the checkout of the merge commit of a pull request (or of a train draft): its first parent is the base. The base is built
# in a worktree of its own with its own web/budget/, and weighed with the scripts of this checkout, so a base from before these scripts is
# weighed too.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

base="$(git rev-parse --verify --quiet "${BASE_REF:-HEAD^1}^{commit}" || true)"
if [ -z "$base" ]; then
  echo "No base to weigh against (the checkout is not a merge commit): the growth is not judged."
  exit 0
fi
scratch="$(mktemp -d)"
trap 'git worktree remove --force "$scratch/base" >/dev/null 2>&1 || true; rm -rf "$scratch"' EXIT

git worktree add --detach "$scratch/base" "$base" >/dev/null
# A base from before the allowance was a file has none to hold the pull request to: the one pull request that adds it is not judged.
if [ ! -f "$scratch/base/web/budget/growthInitialJsGzip.json" ]; then
  echo "The base has no allowance for growth (web/budget/growthInitialJsGzip.json): the growth is not judged."
  exit 0
fi
cd "$scratch/base/web"
if cmp -s package-lock.json "$OLDPWD/package-lock.json"; then
  ln -s "$OLDPWD/node_modules" node_modules
else
  npm ci --no-audit --no-fund
fi
npx vite build >/dev/null
cd "$OLDPWD"
node scripts/check-budget.ts --dist "$scratch/base/web/dist" --budget "$scratch/base/web/budget" --weight "$scratch/weight.json"
node scripts/check-growth.ts "$scratch/weight.json"
